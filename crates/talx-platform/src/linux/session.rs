//! Which desktop this is and how it shows windows. Nothing else in the crate looks at these
//! environment variables, so there is one place to correct when a desktop surprises us.

use std::sync::OnceLock;

/// Only as fine as the differences we have to handle.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Desktop {
    /// GNOME and everything built on its compositor.
    Gnome,
    Kde,
    Sway,
    Hyprland,
    Cinnamon,
    Xfce,
    Mate,
    Cosmic,
    Pantheon,
    Other,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Session {
    pub desktop: Desktop,
    pub wayland: bool,
    /// An X server answers: the session itself, or XWayland inside a Wayland session.
    pub x11: bool,
    name: Option<String>,
}

/// What desktops call themselves in `XDG_CURRENT_DESKTOP`, in lower case, and what people call them.
const DESKTOPS: &[(&str, &str, Desktop)] = &[
    ("gnome", "GNOME", Desktop::Gnome),
    ("gnome-classic", "GNOME", Desktop::Gnome),
    ("unity", "Unity", Desktop::Gnome),
    ("kde", "KDE Plasma", Desktop::Kde),
    ("sway", "Sway", Desktop::Sway),
    ("hyprland", "Hyprland", Desktop::Hyprland),
    ("x-cinnamon", "Cinnamon", Desktop::Cinnamon),
    ("cinnamon", "Cinnamon", Desktop::Cinnamon),
    ("xfce", "Xfce", Desktop::Xfce),
    ("mate", "MATE", Desktop::Mate),
    ("cosmic", "COSMIC", Desktop::Cosmic),
    ("pantheon", "elementary", Desktop::Pantheon),
    ("budgie", "Budgie", Desktop::Other),
    ("lxqt", "LXQt", Desktop::Other),
    ("lxde", "LXDE", Desktop::Other),
    ("deepin", "Deepin", Desktop::Other),
    ("dde", "Deepin", Desktop::Other),
    ("niri", "niri", Desktop::Other),
    ("river", "river", Desktop::Other),
    ("labwc", "labwc", Desktop::Other),
    ("wayfire", "Wayfire", Desktop::Other),
    ("i3", "i3", Desktop::Other),
];

impl Session {
    pub fn current() -> &'static Session {
        static CURRENT: OnceLock<Session> = OnceLock::new();
        CURRENT.get_or_init(|| Session::from_env(|name| std::env::var(name).ok()))
    }

    fn from_env(env: impl Fn(&str) -> Option<String>) -> Self {
        let get = |name: &str| env(name).filter(|value| !value.is_empty());
        let wayland =
            get("WAYLAND_DISPLAY").is_some() || get("XDG_SESSION_TYPE").as_deref() == Some("wayland");
        let (desktop, name) = desktop(&get);
        Self { desktop, wayland, x11: get("DISPLAY").is_some(), name }
    }

    /// "GNOME on Wayland".
    pub fn title(&self) -> String {
        let name = self.name.as_deref().unwrap_or("Linux");
        match (self.wayland, self.x11) {
            (true, _) => format!("{name} on Wayland"),
            (false, true) => format!("{name} on X11"),
            (false, false) => name.to_string(),
        }
    }

    /// Whether programs may type through the compositor, which is how `wtype` works. GNOME and KDE
    /// refuse this to everybody; the others nearly all allow it.
    pub fn takes_virtual_keyboards(&self) -> bool {
        self.wayland && !matches!(self.desktop, Desktop::Gnome | Desktop::Kde | Desktop::Pantheon)
    }
}

fn desktop(get: &impl Fn(&str) -> Option<String>) -> (Desktop, Option<String>) {
    // A list such as "ubuntu:GNOME" or "Budgie:GNOME", the most specific name first.
    let list = get("XDG_CURRENT_DESKTOP").or_else(|| get("XDG_SESSION_DESKTOP")).unwrap_or_default();
    let known = |name: &str| {
        let name = name.to_lowercase();
        DESKTOPS
            .iter()
            .find(|(id, ..)| *id == name)
            .map(|(_, title, desktop)| (*desktop, Some(title.to_string())))
    };
    if let Some(found) = list.split(':').find_map(known) {
        return found;
    }
    // Set by the compositors themselves, also when they were started by hand from a console.
    for (variable, name) in
        [("SWAYSOCK", "sway"), ("HYPRLAND_INSTANCE_SIGNATURE", "hyprland"), ("KDE_FULL_SESSION", "kde")]
    {
        if get(variable).is_some() {
            if let Some(found) = known(name) {
                return found;
            }
        }
    }
    let own_name = list.split(':').next().filter(|name| !name.is_empty()).map(str::to_string);
    (Desktop::Other, own_name)
}

#[cfg(test)]
impl Session {
    pub fn for_test(desktop: Desktop, wayland: bool) -> Self {
        Self { desktop, wayland, x11: true, name: None }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn session(env: &[(&str, &str)]) -> Session {
        Session::from_env(|name| env.iter().find(|(n, _)| *n == name).map(|(_, v)| v.to_string()))
    }

    /// The environment, then the name, the desktop and whether it has the wlr clipboard.
    type Case = (&'static [(&'static str, &'static str)], &'static str, Desktop, bool);

    #[test]
    fn real_sessions_are_recognised() {
        let cases: &[Case] = &[
            (
                &[
                    ("XDG_CURRENT_DESKTOP", "ubuntu:GNOME"),
                    ("WAYLAND_DISPLAY", "wayland-0"),
                    ("DISPLAY", ":0"),
                ],
                "GNOME on Wayland",
                Desktop::Gnome,
                false,
            ),
            (
                &[("XDG_CURRENT_DESKTOP", "KDE"), ("XDG_SESSION_TYPE", "x11"), ("DISPLAY", ":0")],
                "KDE Plasma on X11",
                Desktop::Kde,
                false,
            ),
            (
                &[("SWAYSOCK", "/run/s"), ("WAYLAND_DISPLAY", "wayland-1")],
                "Sway on Wayland",
                Desktop::Sway,
                true,
            ),
            (
                &[("XDG_CURRENT_DESKTOP", "X-Cinnamon"), ("DISPLAY", ":0")],
                "Cinnamon on X11",
                Desktop::Cinnamon,
                false,
            ),
            // Budgie names GNOME second, but its compositor is another one.
            (
                &[("XDG_CURRENT_DESKTOP", "Budgie:GNOME"), ("WAYLAND_DISPLAY", "wayland-0")],
                "Budgie on Wayland",
                Desktop::Other,
                true,
            ),
            (
                &[("XDG_CURRENT_DESKTOP", "Brandnew"), ("XDG_SESSION_TYPE", "wayland")],
                "Brandnew on Wayland",
                Desktop::Other,
                true,
            ),
        ];
        for (env, title, desktop, virtual_keyboards) in cases {
            let session = session(env);
            assert_eq!(session.title(), *title);
            assert_eq!(session.desktop, *desktop, "{title}");
            assert_eq!(session.takes_virtual_keyboards(), *virtual_keyboards, "{title}");
        }
    }

    #[test]
    fn empty_variables_count_as_missing() {
        let session = session(&[("WAYLAND_DISPLAY", ""), ("DISPLAY", ""), ("XDG_CURRENT_DESKTOP", "")]);
        assert_eq!((session.wayland, session.x11, session.title().as_str()), (false, false, "Linux"));
    }
}
