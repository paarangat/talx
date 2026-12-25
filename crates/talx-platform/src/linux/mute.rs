//! Silences the speakers while recording, through whichever sound tool is installed.
//!
//! A file says what was silenced before it happens. If Talx crashes, the next start finds the file
//! and turns the sound back on; without that the user would sit in front of a silent computer.

use super::tools;
use parking_lot::Mutex;
use std::path::Path;

const FILE: &str = "muted.txt";

/// Start and stop come from different threads, and a stop must not overtake its start.
static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

pub fn mute_others(mute: bool, data_dir: &Path) {
    let _guard = ONE_AT_A_TIME.lock();
    let file = data_dir.join(FILE);
    if !mute {
        if let Ok(text) = std::fs::read_to_string(&file) {
            if let Some(output) = Output::parse(&text) {
                output.unmute();
            }
            if std::fs::remove_file(&file).is_err() {
                log::warn!("could not remove the note about the muted sound");
            }
        }
        return;
    }
    // Still there: the sound is already off because of us.
    if file.exists() {
        return;
    }
    let Some(output) = Output::playing() else { return };
    if std::fs::write(&file, output.to_text()).is_ok() && !output.set_mute(true) {
        log::warn!("could not turn the sound off");
        let _ = std::fs::remove_file(&file);
    }
}

/// Where sound comes out.
#[derive(Clone, Debug, PartialEq)]
enum Output {
    /// PulseAudio and PipeWire alike. The name stays the same after a restart.
    Pactl { name: String },
    /// PipeWire. Its numbers change with every restart, so the name is kept to check.
    Wpctl { id: String, name: String },
}

impl Output {
    /// The output in use, unless the user has already turned it off.
    fn playing() -> Option<Self> {
        let (output, silent) = Self::from_pactl().or_else(Self::from_wpctl)?;
        (!silent).then_some(output)
    }

    fn from_pactl() -> Option<(Self, bool)> {
        let name = default_sink(&pactl(&["info"])?)?;
        let silent = pactl(&["get-sink-mute", &name])?.trim().ends_with("yes");
        Some((Self::Pactl { name }, silent))
    }

    fn from_wpctl() -> Option<(Self, bool)> {
        let (id, name) = node(&tools::read_text("wpctl", &["inspect", "@DEFAULT_AUDIO_SINK@"])?)?;
        let silent = tools::read_text("wpctl", &["get-volume", &id])?.contains("[MUTED]");
        Some((Self::Wpctl { id, name }, silent))
    }

    fn unmute(&self) {
        let output = match self {
            Self::Wpctl { id, name } => {
                let is_same = |found: &(String, String)| found.1 == *name;
                let look = |id| node(&tools::read_text("wpctl", &["inspect", id])?).filter(is_same);
                match look(id).or_else(|| look("@DEFAULT_AUDIO_SINK@")) {
                    Some((id, name)) => Self::Wpctl { id, name },
                    None => return log::info!("the muted sound output is gone"),
                }
            }
            Self::Pactl { .. } => self.clone(),
        };
        if !output.set_mute(false) {
            log::warn!("could not turn the sound back on");
        }
    }

    fn set_mute(&self, mute: bool) -> bool {
        let mute = if mute { "1" } else { "0" };
        match self {
            Self::Pactl { name } => tools::run("pactl", &["set-sink-mute", name, mute]),
            Self::Wpctl { id, .. } => tools::run("wpctl", &["set-mute", id, mute]),
        }
    }

    fn to_text(&self) -> String {
        match self {
            Self::Pactl { name } => format!("pactl\n{name}\n"),
            Self::Wpctl { id, name } => format!("wpctl\n{id}\n{name}\n"),
        }
    }

    fn parse(text: &str) -> Option<Self> {
        match text.lines().collect::<Vec<_>>()[..] {
            ["pactl", name] => Some(Self::Pactl { name: name.into() }),
            ["wpctl", id, name] => Some(Self::Wpctl { id: id.into(), name: name.into() }),
            _ => None,
        }
    }
}

/// `pactl` translates its answers, so it is asked in plain English through `env`.
fn pactl(args: &[&str]) -> Option<String> {
    tools::find("pactl")?;
    tools::read_text("env", &[&["LC_ALL=C", "pactl"], args].concat())
}

fn default_sink(info: &str) -> Option<String> {
    let name = info.lines().find_map(|line| line.strip_prefix("Default Sink:"))?.trim();
    // What PulseAudio reports when the computer has no sound output.
    (!name.is_empty() && name != "@DEFAULT_SINK@" && name != "auto_null").then(|| name.to_string())
}

/// Number and name from `wpctl inspect`, which starts with `id 52, type PipeWire:Interface:Node`
/// and goes on with lines such as `* node.name = "alsa_output.pci"`.
fn node(inspect: &str) -> Option<(String, String)> {
    let id = inspect.trim_start().strip_prefix("id ")?.split(',').next()?.trim();
    let name = inspect.lines().find_map(|line| {
        line.trim_start_matches([' ', '*']).strip_prefix("node.name")?.trim_start().strip_prefix('=')
    })?;
    Some((id.to_string(), name.trim().trim_matches('"').to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn answers_of_the_sound_tools_are_understood() {
        let info = "Server Name: PulseAudio (on PipeWire 1.0.5)\nDefault Sink: alsa_output.pci-0000.analog-stereo\nDefault Source: mic\n";
        assert_eq!(default_sink(info).as_deref(), Some("alsa_output.pci-0000.analog-stereo"));
        assert_eq!(default_sink("Default Sink: auto_null\n"), None);
        let inspect = "id 52, type PipeWire:Interface:Node\n    audio.channels = \"2\"\n  * node.description = \"Speakers\"\n  * node.name = \"alsa_output.pci-0000\"\n";
        assert_eq!(node(inspect), Some(("52".into(), "alsa_output.pci-0000".into())));
    }

    #[test]
    fn the_note_survives_a_restart() {
        for output in [
            Output::Pactl { name: "speakers".into() },
            Output::Wpctl { id: "52".into(), name: "speakers".into() },
        ] {
            assert_eq!(Output::parse(&output.to_text()), Some(output));
        }
        assert_eq!(Output::parse("half a no"), None);
    }
}
