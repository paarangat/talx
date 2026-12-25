//! Styles, and which one an app gets.

use super::{Result, Store, StoreError};
use crate::*;
use rusqlite::{params, Connection, OptionalExtension};

const EMAIL: &str = "email";
const CHAT: &str = "chat";
const CODE: &str = "code";
const EVERYTHING_ELSE: &str = "default";

/// Own styles are listed after Code and before Everything else.
const OWN_PLACE: i64 = 100;
const LAST_PLACE: i64 = 1000;

/// Shown in the style from the start. Taking one out of the list therefore means something: the
/// app then gets "Everything else", not the guess below.
#[cfg(target_os = "macos")]
const SHOWN: &[(&str, &str, &str)] = &[
    (EMAIL, "com.apple.mail", "Mail"),
    (EMAIL, "com.microsoft.Outlook", "Outlook"),
    (CHAT, "com.apple.MobileSMS", "Messages"),
    (CHAT, "com.tinyspeck.slackmacgap", "Slack"),
    (CHAT, "net.whatsapp.WhatsApp", "WhatsApp"),
    (CODE, "com.apple.Terminal", "Terminal"),
    (CODE, "com.microsoft.VSCode", "Visual Studio Code"),
    (CODE, "com.todesktop.230313mzl4w4u92", "Cursor"),
];
#[cfg(windows)]
const SHOWN: &[(&str, &str, &str)] = &[
    (EMAIL, "outlook.exe", "Outlook"),
    (EMAIL, "olk.exe", "Outlook (new)"),
    (CHAT, "slack.exe", "Slack"),
    (CHAT, "ms-teams.exe", "Teams"),
    (CHAT, "whatsapp.exe", "WhatsApp"),
    (CODE, "windowsterminal.exe", "Terminal"),
    (CODE, "code.exe", "Visual Studio Code"),
    (CODE, "cursor.exe", "Cursor"),
];
#[cfg(not(any(target_os = "macos", windows)))]
const SHOWN: &[(&str, &str, &str)] = &[
    (EMAIL, "thunderbird", "Thunderbird"),
    (EMAIL, "org.gnome.Evolution", "Evolution"),
    (CHAT, "Slack", "Slack"),
    (CHAT, "discord", "Discord"),
    (CODE, "org.gnome.Terminal", "Terminal"),
    (CODE, "code", "Visual Studio Code"),
    (CODE, "cursor", "Cursor"),
];

/// Ids in lower case, without ".exe". A trailing dot matches every id that starts so.
const GUESSES: &[(&str, &[&str])] = &[
    (
        EMAIL,
        &[
            "com.apple.mail",
            "com.microsoft.outlook",
            "com.superhuman.electron",
            "com.superhuman.mail",
            "com.readdle.smartemail-mac",
            "com.readdle.sparkdesktop",
            "it.bloop.airmail2",
            "com.mimestream.mimestream",
            "org.mozilla.thunderbird",
            "com.canarymail.mac",
            "io.canarymail.mac",
            "com.freron.mailmate",
            "ch.protonmail.desktop",
            "com.missiveapp.osx",
            "com.hey.app.desktop",
            "outlook",
            "olk",
            "thunderbird",
            "superhuman",
            "spark",
            "hxoutlook",
            "mailbird",
            "emclient",
            "missive",
            "proton mail",
            "org.gnome.evolution",
            "evolution",
            "geary",
            "org.gnome.geary",
            "kmail",
            "org.kde.kmail2",
            "mailspring",
            "betterbird",
            "claws-mail",
        ],
    ),
    (
        CHAT,
        &[
            "com.tinyspeck.slackmacgap",
            "com.hnc.discord",
            "com.apple.mobilesms",
            "net.whatsapp.whatsapp",
            "ru.keepcoder.telegram",
            "com.tdesktop.telegram",
            "org.telegram.desktop",
            "com.microsoft.teams",
            "com.microsoft.teams2",
            "org.whispersystems.signal-desktop",
            "com.facebook.archon",
            "us.zoom.xos",
            "com.automattic.beeper.desktop",
            "im.riot.app",
            "com.linkedin.linkedin",
            "jp.naver.line.mac",
            "com.tencent.xinwechat",
            "com.google.chat",
            "slack",
            "discord",
            "whatsapp",
            "whatsapp.root",
            "telegram",
            "telegram-desktop",
            "telegramdesktop",
            "teams",
            "ms-teams",
            "teams-for-linux",
            "signal",
            "messenger",
            "zoom",
            "beeper",
            "element",
            "line",
            "wechat",
            "weixin",
            "phonelink",
            "org.gnome.fractal",
            "fractal",
            "skype",
        ],
    ),
    (
        CODE,
        &[
            "com.apple.terminal",
            "com.googlecode.iterm2",
            "dev.warp.",
            "com.mitchellh.ghostty",
            "org.alacritty",
            "io.alacritty",
            "net.kovidgoyal.kitty",
            "com.github.wez.wezterm",
            "com.microsoft.vscode",
            "com.microsoft.vscodeinsiders",
            "com.vscodium",
            "com.todesktop.230313mzl4w4u92",
            "com.exafunction.windsurf",
            "com.apple.dt.xcode",
            "dev.zed.",
            "com.sublimetext.",
            "com.jetbrains.",
            "com.google.android.studio",
            "com.panic.nova",
            "com.neovide.neovide",
            "co.zeit.hyper",
            "com.openai.codex",
            "com.anthropic.claudecode",
            "code",
            "code - insiders",
            "code-insiders",
            "vscodium",
            "codium",
            "cursor",
            "windsurf",
            "zed",
            "devenv",
            "sublime_text",
            "subl",
            "idea64",
            "idea",
            "pycharm64",
            "webstorm64",
            "phpstorm64",
            "clion64",
            "goland64",
            "rider64",
            "rubymine64",
            "rustrover64",
            "datagrip64",
            "studio64",
            "jetbrains-",
            "notepad++",
            "windowsterminal",
            "wt",
            "conhost",
            "openconsole",
            "cmd",
            "powershell",
            "pwsh",
            "mintty",
            "wezterm-gui",
            "alacritty",
            "warp",
            "kitty",
            "ghostty",
            "tabby",
            "hyper",
            "putty",
            "org.gnome.terminal",
            "gnome-terminal",
            "gnome-terminal-server",
            "org.gnome.console",
            "kgx",
            "konsole",
            "org.kde.konsole",
            "xterm",
            "tilix",
            "com.gexperts.tilix",
            "terminator",
            "xfce4-terminal",
            "ptyxis",
            "org.gnome.ptyxis",
            "org.wezfurlong.wezterm",
            "foot",
            "emacs",
            "gvim",
            "neovide",
            "org.gnome.builder",
            "kate",
            "org.kde.kate",
        ],
    ),
];

fn normal(id: &str) -> String {
    let id = id.trim().to_lowercase();
    id.strip_suffix(".exe").map(str::to_string).unwrap_or(id)
}

fn guess(id: &str) -> Option<&'static str> {
    let id = normal(id);
    // The person has seen this app in a style and taken it out.
    if SHOWN.iter().any(|(_, shown, _)| normal(shown) == id) {
        return None;
    }
    let fits =
        |known: &&str| if known.ends_with(['.', '-']) { id.starts_with(*known) } else { id == **known };
    GUESSES.iter().find(|(_, known)| known.iter().any(&fits)).map(|(style, _)| *style)
}

fn built_in() -> [(i64, Style); 4] {
    let style = |id: &str, name: &str, strength, drop_final_stop| Style {
        id: id.into(),
        name: name.into(),
        built_in: true,
        strength,
        apps: SHOWN
            .iter()
            .filter(|(s, ..)| *s == id)
            .map(|(_, app, name)| AppRef { id: app.to_string(), name: name.to_string() })
            .collect(),
        instructions: String::new(),
        drop_final_stop,
        lower_case: false,
        press_enter: false,
    };
    [
        (0, style(EMAIL, "Email", Strength::Medium, false)),
        (1, style(CHAT, "Chat", Strength::Light, true)),
        (2, style(CODE, "Code", Strength::Light, false)),
        (LAST_PLACE, style(EVERYTHING_ELSE, "Everything else", Strength::Medium, false)),
    ]
}

/// Adds the built-in styles that are missing.
pub fn create_built_in(conn: &Connection) -> Result<()> {
    for (place, style) in built_in() {
        conn.execute(
            "INSERT OR IGNORE INTO styles (id, place, json) VALUES (?1, ?2, ?3)",
            params![style.id, place, serde_json::to_string(&style)?],
        )?;
    }
    Ok(())
}

pub fn all(conn: &Connection) -> Result<Vec<Style>> {
    let mut select = conn.prepare_cached("SELECT id, json FROM styles ORDER BY place, rowid")?;
    let rows = select.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?;
    let mut styles = Vec::new();
    for row in rows {
        let (id, json) = row?;
        // An unreadable built-in style is as good as new; an own one cannot be made up.
        match serde_json::from_str(&json) {
            Ok(style) => styles.push(style),
            Err(_) => styles.extend(built_in().into_iter().map(|(_, s)| s).find(|s| s.id == id)),
        }
    }
    Ok(styles)
}

fn write(conn: &Connection, style: &Style) -> Result<()> {
    conn.execute(
        "INSERT INTO styles (id, place, json) VALUES (?1, ?2, ?3) ON CONFLICT (id) DO UPDATE SET json = excluded.json",
        params![style.id, OWN_PLACE, serde_json::to_string(style)?],
    )?;
    Ok(())
}

/// For imports: own styles are added, existing ones stay, and no app changes sides.
pub fn merge(conn: &Connection, s: &Style) -> Result<bool> {
    let existing = all(conn)?;
    if s.built_in || s.id.is_empty() || existing.iter().any(|o| o.id == s.id || o.name == s.name) {
        return Ok(false);
    }
    let taken = |a: &AppRef| existing.iter().any(|o| o.apps.iter().any(|x| normal(&x.id) == normal(&a.id)));
    write(conn, &Style { apps: s.apps.iter().filter(|a| !taken(a)).cloned().collect(), ..s.clone() })?;
    Ok(true)
}

impl Store {
    pub fn styles(&self) -> Result<Vec<Style>> {
        all(&self.lock())
    }

    /// Empty id creates. An app belongs to one style, so adding it here takes it from the others.
    pub fn save_style(&self, s: &Style) -> Result<Style> {
        let mut conn = self.lock();
        let tx = conn.transaction()?;
        let existing = all(&tx)?;
        let mut new = Style { name: s.name.trim().to_string(), ..s.clone() };
        match existing.iter().find(|o| o.id == s.id) {
            Some(old) if old.built_in => (new.name, new.built_in) = (old.name.clone(), true),
            _ => new.built_in = false,
        }
        if new.name.is_empty() {
            return Err(StoreError::Invalid("Give the style a name.".into()));
        }
        if new.id.is_empty() {
            new.id = new_id();
        }
        let mut seen: Vec<String> = Vec::new();
        new.apps.retain(|a| {
            let id = normal(&a.id);
            let first = !id.is_empty() && !seen.contains(&id);
            seen.push(id);
            first && s.id != EVERYTHING_ELSE
        });
        for other in existing.iter().filter(|o| o.id != new.id) {
            let mut left = other.clone();
            left.apps.retain(|a| !new.apps.iter().any(|n| normal(&n.id) == normal(&a.id)));
            if left.apps.len() < other.apps.len() {
                write(&tx, &left)?;
            }
        }
        write(&tx, &new)?;
        tx.commit()?;
        Ok(new)
    }

    pub fn delete_style(&self, id: &str) -> Result<()> {
        let conn = self.lock();
        let json: Option<String> =
            conn.query_row("SELECT json FROM styles WHERE id = ?1", [id], |r| r.get(0)).optional()?;
        let style = json.ok_or(StoreError::NotFound)?;
        if serde_json::from_str::<Style>(&style).is_ok_and(|s| s.built_in) {
            return Err(StoreError::Invalid("The built-in styles stay. You can change what they do.".into()));
        }
        conn.execute("DELETE FROM styles WHERE id = ?1", [id])?;
        Ok(())
    }

    /// The style for an app: an exact app match, then the built-in guess (mail, chat, code), then
    /// "Everything else".
    pub fn style_for(&self, app: Option<&AppRef>) -> Result<Style> {
        let mut styles = self.styles()?;
        let chosen = app.and_then(|app| {
            let id = normal(&app.id);
            styles
                .iter()
                .position(|s| s.apps.iter().any(|a| normal(&a.id) == id))
                .or_else(|| guess(&app.id).and_then(|g| styles.iter().position(|s| s.id == g)))
        });
        let everything_else = || styles.iter().position(|s| s.id == EVERYTHING_ELSE);
        match chosen.or_else(everything_else) {
            Some(at) => Ok(styles.swap_remove(at)),
            None => Err(StoreError::NotFound),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn apps_get_the_style_people_expect() {
        let store = Store::open_in_memory().unwrap();
        let of = |id: &str| store.style_for(Some(&AppRef { id: id.into(), name: String::new() })).unwrap().id;
        for (id, style) in [
            ("com.readdle.SparkDesktop", "email"),
            ("OUTLOOK.EXE", "email"),
            ("com.microsoft.teams2", "chat"),
            ("telegram.exe", "chat"),
            ("com.jetbrains.intellij.ce", "code"),
            ("jetbrains-idea", "code"),
            ("dev.zed.Zed", "code"),
            ("powershell.exe", "code"),
            ("com.apple.Notes", "default"),
            ("chrome.exe", "default"),
            ("", "default"),
        ] {
            assert_eq!(of(id), style, "{id}");
        }
        assert_eq!(store.style_for(None).unwrap().id, "default");
    }

    #[test]
    fn taking_an_app_out_of_a_style_sticks() {
        let store = Store::open_in_memory().unwrap();
        let mut chat = store.styles().unwrap().remove(1);
        let app = chat.apps.remove(0);
        store.save_style(&chat).unwrap();
        assert_eq!(store.style_for(Some(&app)).unwrap().id, "default");
    }

    #[test]
    fn an_app_belongs_to_one_style_and_built_ins_stay() {
        let store = Store::open_in_memory().unwrap();
        let app = store.styles().unwrap()[1].apps[0].clone();
        let own = Style {
            id: String::new(),
            name: "Family".into(),
            built_in: true,
            apps: vec![app.clone()],
            ..store.styles().unwrap()[1].clone()
        };
        let own = store.save_style(&own).unwrap();
        assert!(!own.built_in);
        assert_eq!(store.style_for(Some(&app)).unwrap().id, own.id);
        let names: Vec<String> = store.styles().unwrap().into_iter().map(|s| s.name).collect();
        assert_eq!(names, ["Email", "Chat", "Code", "Family", "Everything else"]);

        let mut email = store.styles().unwrap().remove(0);
        email.name = "Post".into();
        email.lower_case = true;
        email = store.save_style(&email).unwrap();
        assert!(email.name == "Email" && email.lower_case);
        assert!(matches!(store.delete_style("email"), Err(StoreError::Invalid(_))));
        store.delete_style(&own.id).unwrap();
        assert_eq!(store.styles().unwrap().len(), 4);
    }
}
