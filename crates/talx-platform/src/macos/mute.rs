//! Silences the speakers during a dictation and brings them back, also after a crash.
//!
//! What was silenced is written to a file *before* it happens. Whoever starts next finds the file
//! and repairs the sound.

use super::rules::{read_silenced, write_silenced, Silenced};
use objc2_core_audio::{
    kAudioDevicePropertyDeviceUID, kAudioDevicePropertyMute,
    kAudioHardwarePropertyDefaultOutputDevice, kAudioHardwarePropertyTranslateUIDToDevice,
    kAudioObjectPropertyElementMain, kAudioObjectPropertyScopeGlobal,
    kAudioObjectPropertyScopeOutput, kAudioObjectSystemObject, AudioObjectGetPropertyData,
    AudioObjectID, AudioObjectIsPropertySettable, AudioObjectPropertyAddress,
    AudioObjectSetPropertyData,
};
use objc2_core_foundation::{CFRetained, CFString};
use parking_lot::Mutex;
use std::ffi::c_void;
use std::path::Path;
use std::ptr::{null, NonNull};

/// The volume slider of the menu bar, 'vmvc'. For devices that have no mute switch.
const VOLUME_SLIDER: u32 = u32::from_be_bytes(*b"vmvc");

// The framework that provides the volume slider.
#[link(name = "AudioToolbox", kind = "framework")]
extern "C" {}

const FILE: &str = "silenced-speakers";

static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

pub fn mute_others(mute: bool, data_dir: &Path) {
    let _one = ONE_AT_A_TIME.lock();
    let file = data_dir.join(FILE);
    let silenced = std::fs::read_to_string(&file).map(|text| read_silenced(&text));
    let silenced = silenced.unwrap_or_default();
    if mute {
        silence(silenced, &file);
    } else if !silenced.is_empty() {
        // A headset that is gone for now stays on the list until it is back.
        save(
            &file,
            &silenced
                .into_iter()
                .filter(|s| !bring_back(s))
                .collect::<Vec<_>>(),
        );
    }
}

fn silence(mut silenced: Vec<Silenced>, file: &Path) {
    let system = kAudioObjectSystemObject as AudioObjectID;
    let speaker = read(system, kAudioHardwarePropertyDefaultOutputDevice, GLOBAL);
    let Some((speaker, device)) = speaker.and_then(|id| Some((id, uid(id)?))) else {
        return;
    };
    if silenced.iter().any(|s| s.device == device) {
        return;
    }
    let has_switch = is_settable(speaker, kAudioDevicePropertyMute);
    let volume = if has_switch {
        match read::<u32>(speaker, kAudioDevicePropertyMute, OUTPUT) {
            Some(0) => None,
            // Already muted by the user, who should find it that way again.
            _ => return,
        }
    } else {
        match read::<f32>(speaker, VOLUME_SLIDER, OUTPUT) {
            Some(volume) if volume > 0.0 => Some(volume),
            _ => return,
        }
    };
    silenced.push(Silenced { device, volume });
    // Without the note, a crash would leave the user without sound. Then rather play on.
    if !save(file, &silenced) {
        return;
    }
    if has_switch {
        write(speaker, kAudioDevicePropertyMute, 1u32);
    } else {
        write(speaker, VOLUME_SLIDER, 0f32);
    }
}

/// True when this device is done. If the user already turned the sound on again, that stays.
fn bring_back(silenced: &Silenced) -> bool {
    let Some(speaker) = find(&silenced.device) else {
        return false;
    };
    match silenced.volume {
        None if read(speaker, kAudioDevicePropertyMute, OUTPUT) == Some(1u32) => {
            write(speaker, kAudioDevicePropertyMute, 0u32)
        }
        Some(volume) if read(speaker, VOLUME_SLIDER, OUTPUT) == Some(0f32) => {
            write(speaker, VOLUME_SLIDER, volume)
        }
        _ => true,
    }
}

fn save(file: &Path, silenced: &[Silenced]) -> bool {
    let result = if silenced.is_empty() {
        std::fs::remove_file(file)
    } else {
        std::fs::write(file, write_silenced(silenced))
    };
    if let Err(error) = &result {
        log::warn!("could not note which speakers are silenced: {error}");
    }
    result.is_ok()
}

// ───────────────────────────── CoreAudio ─────────────────────────────

const GLOBAL: u32 = kAudioObjectPropertyScopeGlobal;
const OUTPUT: u32 = kAudioObjectPropertyScopeOutput;

/// The plain values that CoreAudio reads and writes here. Any bytes are valid for them.
trait Value: Copy + Default {}
impl Value for u32 {}
impl Value for f32 {}

fn address(selector: u32, scope: u32) -> AudioObjectPropertyAddress {
    AudioObjectPropertyAddress {
        mSelector: selector,
        mScope: scope,
        mElement: kAudioObjectPropertyElementMain,
    }
}

fn read<T: Value>(object: AudioObjectID, selector: u32, scope: u32) -> Option<T> {
    let mut value = T::default();
    let mut size = size_of::<T>() as u32;
    // SAFETY: `value` has room for `size` bytes and any bytes make a valid `T`.
    let status = unsafe {
        AudioObjectGetPropertyData(
            object,
            NonNull::from(&address(selector, scope)),
            0,
            null(),
            NonNull::from(&mut size),
            NonNull::from(&mut value).cast(),
        )
    };
    (status == 0 && size as usize == size_of::<T>()).then_some(value)
}

fn write<T: Value>(object: AudioObjectID, selector: u32, value: T) -> bool {
    // SAFETY: `value` is `size_of::<T>()` bytes long and only read during the call.
    let status = unsafe {
        AudioObjectSetPropertyData(
            object,
            NonNull::from(&address(selector, OUTPUT)),
            0,
            null(),
            size_of::<T>() as u32,
            NonNull::from(&value).cast(),
        )
    };
    status == 0
}

fn is_settable(object: AudioObjectID, selector: u32) -> bool {
    let mut settable = 0;
    let (address, answer) = (address(selector, OUTPUT), NonNull::from(&mut settable));
    // SAFETY: both pointers are to locals that outlive the call.
    let status = unsafe { AudioObjectIsPropertySettable(object, NonNull::from(&address), answer) };
    status == 0 && settable != 0
}

/// The name of a device that stays the same across restarts, unlike its number.
fn uid(device: AudioObjectID) -> Option<String> {
    let mut value: *const CFString = null();
    let mut size = size_of::<*const CFString>() as u32;
    // SAFETY: this property is a `CFStringRef`, for which `value` has room.
    let status = unsafe {
        AudioObjectGetPropertyData(
            device,
            NonNull::from(&address(kAudioDevicePropertyDeviceUID, GLOBAL)),
            0,
            null(),
            NonNull::from(&mut size),
            NonNull::from(&mut value).cast(),
        )
    };
    let value = NonNull::new(value.cast_mut()).filter(|_| status == 0)?;
    // SAFETY: the caller has to release what this property returns.
    Some(unsafe { CFRetained::from_raw(value) }.to_string())
}

fn find(uid: &str) -> Option<AudioObjectID> {
    let uid = CFString::from_str(uid);
    let name: *const CFString = &*uid;
    let mut device: AudioObjectID = 0;
    let mut size = size_of::<AudioObjectID>() as u32;
    // SAFETY: the question is a pointer to a `CFStringRef` that is alive during the call, and
    // `device` has room for the answer.
    let status = unsafe {
        AudioObjectGetPropertyData(
            kAudioObjectSystemObject as AudioObjectID,
            NonNull::from(&address(kAudioHardwarePropertyTranslateUIDToDevice, GLOBAL)),
            size_of::<*const CFString>() as u32,
            (&raw const name).cast::<c_void>(),
            NonNull::from(&mut size),
            NonNull::from(&mut device).cast(),
        )
    };
    (status == 0 && device != 0).then_some(device)
}
