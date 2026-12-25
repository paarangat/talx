//! Asks CoreAudio how a microphone is connected.
// Adapted from handy-recorder (https://github.com/handy-computer/handy-recorder), MIT,
// Copyright (c) 2026 handy-computer.

use objc2_core_audio::{
    kAudioDevicePropertyDeviceUID, kAudioDevicePropertyTransportType, kAudioHardwarePropertyDevices,
    kAudioObjectPropertyElementMain, kAudioObjectPropertyScopeGlobal, kAudioObjectSystemObject,
    AudioObjectGetPropertyData, AudioObjectGetPropertyDataSize, AudioObjectID, AudioObjectPropertyAddress,
    AudioObjectPropertySelector,
};
use objc2_core_foundation::{CFRetained, CFString};
use std::ptr::{null, null_mut, NonNull};

/// The `kAudioDeviceTransportType…` of the device with this UID.
pub(super) fn transport(uid: &str) -> Option<u32> {
    let device = devices().into_iter().find(|&device| device_uid(device).as_deref() == Some(uid))?;
    let mut value = 0u32;
    // SAFETY: `value` is as large as the size given.
    unsafe {
        read(device, kAudioDevicePropertyTransportType, NonNull::from(&mut value).cast(), size_of::<u32>())
    }
    .then_some(value)
}

fn address(selector: AudioObjectPropertySelector) -> AudioObjectPropertyAddress {
    AudioObjectPropertyAddress {
        mSelector: selector,
        mScope: kAudioObjectPropertyScopeGlobal,
        mElement: kAudioObjectPropertyElementMain,
    }
}

/// Reads one property and says whether all `bytes` of it arrived.
///
/// # Safety
/// `out` must be valid for writing `bytes` bytes of the property's type.
unsafe fn read(
    object: AudioObjectID,
    selector: AudioObjectPropertySelector,
    out: NonNull<std::ffi::c_void>,
    bytes: usize,
) -> bool {
    let address = address(selector);
    let mut size = bytes as u32;
    let status =
        AudioObjectGetPropertyData(object, NonNull::from(&address), 0, null(), NonNull::from(&mut size), out);
    status == 0 && size as usize == bytes
}

fn devices() -> Vec<AudioObjectID> {
    let system = kAudioObjectSystemObject as AudioObjectID;
    let address = address(kAudioHardwarePropertyDevices);
    let mut size = 0u32;
    // SAFETY: the address and the size outlive the call.
    let status = unsafe {
        AudioObjectGetPropertyDataSize(system, NonNull::from(&address), 0, null(), NonNull::from(&mut size))
    };
    let count = size as usize / size_of::<AudioObjectID>();
    if status != 0 || count == 0 {
        return Vec::new();
    }
    let mut ids = vec![0 as AudioObjectID; count];
    // SAFETY: `ids` has room for exactly the size given. A device that vanished in between makes
    // the read come back short, which counts as "no answer".
    let complete = unsafe {
        read(
            system,
            kAudioHardwarePropertyDevices,
            NonNull::from(ids.as_mut_slice()).cast(),
            count * size_of::<AudioObjectID>(),
        )
    };
    if complete {
        ids
    } else {
        Vec::new()
    }
}

fn device_uid(device: AudioObjectID) -> Option<String> {
    let mut uid: *mut CFString = null_mut();
    // SAFETY: the property is one CFString pointer.
    let complete = unsafe {
        read(
            device,
            kAudioDevicePropertyDeviceUID,
            NonNull::from(&mut uid).cast(),
            size_of::<*mut CFString>(),
        )
    };
    // SAFETY: CoreAudio hands the string over with one reference, which `from_raw` takes on.
    complete.then(|| NonNull::new(uid).map(|uid| unsafe { CFRetained::from_raw(uid) }.to_string())).flatten()
}
