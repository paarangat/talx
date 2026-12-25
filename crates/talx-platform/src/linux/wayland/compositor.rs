//! Sway and Hyprland let programs ask which windows there are. The others do not.

use crate::system::apps;
use crate::system::session::{Desktop, Session};
use crate::system::tools;
use serde_json::Value;
use talx_core::AppRef;

/// A window, reduced to what we need.
#[derive(Debug, PartialEq)]
struct Window {
    app: String,
    pid: u64,
    focused: bool,
}

pub fn front(session: &Session) -> Option<AppRef> {
    let windows = match session.desktop {
        Desktop::Hyprland => vec![hyprland_window(&ask("hyprctl", &["-j", "activewindow"])?, true)?],
        _ => windows(session)?,
    };
    let front = windows.into_iter().find(|window| window.focused)?;
    is_other(&front).then(|| apps::app_ref(&front.app, None))
}

pub fn running(session: &Session) -> Vec<AppRef> {
    let windows = windows(session).unwrap_or_default();
    apps::tidy(windows.iter().filter(|w| is_other(w)).map(|w| apps::app_ref(&w.app, None)).collect())
}

fn windows(session: &Session) -> Option<Vec<Window>> {
    match session.desktop {
        Desktop::Sway => Some(sway_windows(&ask("swaymsg", &["-t", "get_tree", "-r"])?)),
        Desktop::Hyprland => {
            let clients = ask("hyprctl", &["-j", "clients"])?;
            Some(clients.as_array()?.iter().filter_map(|client| hyprland_window(client, false)).collect())
        }
        _ => None,
    }
}

fn is_other(window: &Window) -> bool {
    window.pid != u64::from(std::process::id())
}

fn ask(program: &str, args: &[&str]) -> Option<Value> {
    serde_json::from_slice(&tools::read(program, args, tools::TIMEOUT)?).ok()
}

/// Screens, workspaces and windows are nested; only windows have an app.
fn sway_windows(node: &Value) -> Vec<Window> {
    let children = ["nodes", "floating_nodes"].iter().filter_map(|key| node[key].as_array()).flatten();
    let mut windows: Vec<Window> = children.flat_map(sway_windows).collect();
    // Old apps, which run in the built-in X server, have a class instead of an id.
    let app = node["app_id"].as_str().or(node["window_properties"]["class"].as_str());
    if let (Some(app), Some(pid)) = (app.filter(|app| !app.is_empty()), node["pid"].as_u64()) {
        windows.push(Window { app: app.into(), pid, focused: node["focused"] == true });
    }
    windows
}

fn hyprland_window(client: &Value, focused: bool) -> Option<Window> {
    let app = client["class"].as_str().filter(|class| !class.is_empty())?;
    Some(Window { app: app.into(), pid: client["pid"].as_u64()?, focused })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn sway_windows_are_found_in_the_tree() {
        let tree = json!({"type": "root", "focused": false, "nodes": [{"type": "output", "nodes": [{
            "type": "workspace", "focused": false, "nodes": [
                {"type": "con", "nodes": [{"app_id": "foot", "pid": 7, "focused": true, "nodes": []}]},
                {"app_id": null, "window_properties": {"class": "Gimp"}, "pid": 8, "focused": false}],
            "floating_nodes": [{"app_id": "org.gnome.Calculator", "pid": 9, "focused": false}]}]}]});
        let window = |app: &str, pid, focused| Window { app: app.into(), pid, focused };
        assert_eq!(
            sway_windows(&tree),
            [window("foot", 7, true), window("Gimp", 8, false), window("org.gnome.Calculator", 9, false)]
        );
    }

    #[test]
    fn an_empty_hyprland_workspace_has_no_app() {
        assert_eq!(hyprland_window(&json!({}), true), None);
        let client = json!({"class": "firefox", "pid": 12, "title": "private"});
        assert_eq!(
            hyprland_window(&client, true),
            Some(Window { app: "firefox".into(), pid: 12, focused: true })
        );
    }
}
