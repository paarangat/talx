//! Which microphones there are, and which one to use.

use handy_recorder::{list_input_devices, InputDevice};
use std::time::Duration;
use talx_core::{CaptureSettings, Microphone};

/// The systems differ too much for one notification mechanism; reading the list is cheap.
const WATCH_EVERY: Duration = Duration::from_secs(3);

pub fn microphones() -> Vec<Microphone> {
    let devices = match list_input_devices() {
        Ok(devices) => devices,
        Err(error) => {
            log::warn!("cannot list microphones: {:?}", error.kind());
            return Vec::new();
        }
    };
    devices.into_iter().filter(|device| !device.is_monitor).map(describe).collect()
}

/// Calls back when a microphone appears, disappears or the default changes.
pub fn watch_microphones(on_change: impl Fn() + Send + 'static) {
    let watch = move || {
        let mut known = microphones();
        loop {
            std::thread::sleep(WATCH_EVERY);
            let now = microphones();
            if now != known {
                known = now;
                // A headset that was just plugged in must win over the microphone still open.
                super::mic::forget_warm();
                on_change();
            }
        }
    };
    if let Err(error) = std::thread::Builder::new().name("talx-mic-watch".into()).spawn(watch) {
        log::warn!("cannot watch microphones: {error}");
    }
}

/// The microphone a recording should use. A microphone somebody picked by hand always wins,
/// Bluetooth or not; if it is unplugged, the system default steps in.
pub(super) fn choose<'a>(capture: &CaptureSettings, all: &'a [Microphone]) -> Option<&'a Microphone> {
    if let Some(picked) = capture.microphone.as_ref().and_then(|id| all.iter().find(|mic| &mic.id == id)) {
        return Some(picked);
    }
    let default = all.iter().find(|mic| mic.is_default).or(all.first())?;
    if !(capture.avoid_bluetooth && default.bluetooth) {
        return Some(default);
    }
    // Opening a headset's microphone turns its music into telephone quality.
    let quiet_choice = all.iter().find(|mic| mic.built_in).or_else(|| all.iter().find(|mic| !mic.bluetooth));
    Some(quiet_choice.unwrap_or(default))
}

fn describe(device: InputDevice) -> Microphone {
    let link = link(&device);
    Microphone {
        bluetooth: link == Link::Bluetooth,
        built_in: link == Link::BuiltIn,
        id: device.id,
        name: device.name,
        is_default: device.is_default,
    }
}

#[derive(PartialEq, Eq)]
enum Link {
    Bluetooth,
    BuiltIn,
    Other,
}

/// PulseAudio and PipeWire say it in the source's name.
#[cfg(target_os = "linux")]
fn link(device: &InputDevice) -> Link {
    if device.id.contains("bluez") {
        Link::Bluetooth
    } else if device.id.contains("alsa_input.pci") || device.id.contains("alsa_input.platform") {
        Link::BuiltIn
    } else {
        Link::Other
    }
}

/// Windows names the bus of the device. The microphone of a headset sits on a bus of its own
/// that is only recognisable by the endpoint's name.
#[cfg(target_os = "windows")]
fn link(device: &InputDevice) -> Link {
    use cpal::traits::{DeviceTrait, HostTrait};
    use cpal::InterfaceType;

    let name = device.name.to_lowercase();
    if name.contains("hands-free") || name.contains("bluetooth") {
        return Link::Bluetooth;
    }
    let found = device.id.parse().ok().and_then(|id| cpal::default_host().device_by_id(&id));
    match found.and_then(|found| found.description().ok()).map(|description| description.interface_type()) {
        Some(InterfaceType::Bluetooth) => Link::Bluetooth,
        Some(InterfaceType::BuiltIn) => Link::BuiltIn,
        _ => Link::Other,
    }
}

#[cfg(target_os = "macos")]
fn link(device: &InputDevice) -> Link {
    use objc2_core_audio::{
        kAudioDeviceTransportTypeBluetooth, kAudioDeviceTransportTypeBluetoothLE,
        kAudioDeviceTransportTypeBuiltIn,
    };

    // The id is "coreaudio:<device UID>".
    let uid = device.id.split_once(':').map_or(device.id.as_str(), |(_, uid)| uid);
    match super::transport_macos::transport(uid) {
        Some(transport)
            if transport == kAudioDeviceTransportTypeBluetooth
                || transport == kAudioDeviceTransportTypeBluetoothLE =>
        {
            Link::Bluetooth
        }
        Some(transport) if transport == kAudioDeviceTransportTypeBuiltIn => Link::BuiltIn,
        _ => Link::Other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mic(id: &str, is_default: bool, bluetooth: bool, built_in: bool) -> Microphone {
        Microphone { id: id.into(), name: id.into(), is_default, bluetooth, built_in }
    }

    #[test]
    fn a_headset_is_only_used_when_picked_by_hand() {
        let all = [
            mic("usb", false, false, false),
            mic("laptop", false, false, true),
            mic("buds", true, true, false),
        ];
        let mut capture = CaptureSettings {
            microphone: None,
            avoid_bluetooth: true,
            ..talx_core::Settings::default().capture
        };
        assert_eq!(choose(&capture, &all).unwrap().id, "laptop");
        assert_eq!(choose(&capture, &all[2..]).unwrap().id, "buds", "better a headset than nothing");

        capture.microphone = Some("buds".into());
        assert_eq!(choose(&capture, &all).unwrap().id, "buds");

        capture.microphone = Some("unplugged".into());
        capture.avoid_bluetooth = false;
        assert_eq!(choose(&capture, &all).unwrap().id, "buds", "falls back to the default");
        assert!(choose(&capture, &[]).is_none());
    }
}
