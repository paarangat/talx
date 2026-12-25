//! Silences the speakers while recording. What we silenced is written down first, so that a crash
//! cannot leave a computer without sound.

use super::os::{Com, take_com_string, wide};
use std::path::Path;
use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
use windows::Win32::Media::Audio::{
    IMMDevice, IMMDeviceEnumerator, MMDeviceEnumerator, eMultimedia, eRender,
};
use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance};
use windows::core::{PCWSTR, Result};

/// One device per line.
const NOTE: &str = "muted-devices.txt";

pub fn mute_others(mute: bool, data_dir: &Path) {
    let _com = Com::start();
    let note = data_dir.join(NOTE);
    let result = if mute {
        silence(&note)
    } else {
        bring_back(&note)
    };
    if let Err(e) = result {
        log::warn!("The speakers could not be switched: {e}");
    }
}

fn silence(note: &Path) -> Result<()> {
    // SAFETY: calls on live interfaces; COM runs on this thread for as long as they live.
    unsafe {
        let device = devices()?.GetDefaultAudioEndpoint(eRender, eMultimedia)?;
        let volume = volume(&device)?;
        if volume.GetMute()?.as_bool() {
            // Silent already, by the user or by us. Either way there is nothing to write down.
            return Ok(());
        }
        let mut ours = read(note);
        ours.push(take_com_string(device.GetId()?));
        if let Err(e) = write(note, &ours) {
            // Better some music in the recording than silence for good.
            log::warn!("The sound stays on, because this could not be written down: {e}");
            return Ok(());
        }
        volume.SetMute(true, std::ptr::null())
    }
}

fn bring_back(note: &Path) -> Result<()> {
    let ours = read(note);
    if ours.is_empty() {
        return Ok(());
    }
    // SAFETY: as in `silence`; the id is NUL-terminated and outlives the call.
    let unmute = |all: &IMMDeviceEnumerator, id: &str| unsafe {
        let device = all.GetDevice(PCWSTR(wide(id).as_ptr()))?;
        volume(&device)?.SetMute(false, std::ptr::null())
    };
    let all = devices()?;
    // Headphones that are unplugged stay silent and stay on the list, until they are back.
    let missing: Vec<String> = ours
        .into_iter()
        .filter(|id| unmute(&all, id).is_err())
        .collect();
    if let Err(e) = write(note, &missing) {
        log::warn!("The list of silenced speakers could not be updated: {e}");
    }
    Ok(())
}

fn devices() -> Result<IMMDeviceEnumerator> {
    // SAFETY: COM runs on this thread, see `mute_others`.
    unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL) }
}

fn volume(device: &IMMDevice) -> Result<IAudioEndpointVolume> {
    // SAFETY: a call on a live interface.
    unsafe { device.Activate(CLSCTX_ALL, None) }
}

fn read(note: &Path) -> Vec<String> {
    let text = std::fs::read_to_string(note).unwrap_or_default();
    text.lines()
        .filter(|l| !l.is_empty())
        .map(str::to_owned)
        .collect()
}

fn write(note: &Path, devices: &[String]) -> std::io::Result<()> {
    if devices.is_empty() {
        return std::fs::remove_file(note);
    }
    std::fs::write(note, devices.join("\n"))
}
