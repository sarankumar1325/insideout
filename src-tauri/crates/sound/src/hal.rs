//! Small safe wrappers over the Core Audio property API.

use objc2_core_audio::*;
use objc2_core_foundation::{CFRetained, CFString};
use std::ffi::c_void;
use std::mem::{size_of, MaybeUninit};
use std::ptr::{null, NonNull};

pub(crate) const SYSTEM: AudioObjectID = kAudioObjectSystemObject as AudioObjectID;
pub(crate) const GLOBAL: u32 = kAudioObjectPropertyScopeGlobal;
pub(crate) const INPUT: u32 = kAudioObjectPropertyScopeInput;
pub(crate) const OUTPUT: u32 = kAudioObjectPropertyScopeOutput;

pub(crate) fn address(selector: u32, scope: u32, element: u32) -> AudioObjectPropertyAddress {
    AudioObjectPropertyAddress {
        mSelector: selector,
        mScope: scope,
        mElement: element,
    }
}

/// Reads a fixed-size plain-data property.
///
/// # Safety
/// `T` must be the property's C type and valid for any bit pattern.
pub(crate) unsafe fn get<T: Copy>(
    object: AudioObjectID,
    selector: u32,
    scope: u32,
    element: u32,
) -> Option<T> {
    let mut address = address(selector, scope, element);
    let mut value = MaybeUninit::<T>::zeroed();
    let mut size = size_of::<T>() as u32;
    let status = AudioObjectGetPropertyData(
        object,
        NonNull::from(&mut address),
        0,
        null(),
        NonNull::from(&mut size),
        NonNull::new(value.as_mut_ptr().cast::<c_void>())?,
    );
    (status == 0 && size as usize == size_of::<T>()).then(|| value.assume_init())
}

/// Reads a variable-length property as raw 8-byte-aligned memory: (storage, byte size).
pub(crate) fn get_bytes(object: AudioObjectID, selector: u32, scope: u32) -> Option<(Vec<u64>, usize)> {
    let mut address = address(selector, scope, 0);
    let mut size = 0u32;
    // SAFETY: all pointers are valid for the duration of the calls.
    unsafe {
        if AudioObjectGetPropertyDataSize(
            object,
            NonNull::from(&mut address),
            0,
            null(),
            NonNull::from(&mut size),
        ) != 0
        {
            return None;
        }
        let mut data = vec![0u64; (size as usize).div_ceil(8).max(1)];
        let status = AudioObjectGetPropertyData(
            object,
            NonNull::from(&mut address),
            0,
            null(),
            NonNull::from(&mut size),
            NonNull::new(data.as_mut_ptr().cast::<c_void>())?,
        );
        (status == 0).then_some((data, size as usize))
    }
}

pub(crate) fn object_list(object: AudioObjectID, selector: u32, scope: u32) -> Vec<AudioObjectID> {
    match get_bytes(object, selector, scope) {
        // SAFETY: the storage is aligned and holds at least `size` initialised bytes.
        Some((data, size)) => unsafe {
            std::slice::from_raw_parts(
                data.as_ptr().cast::<AudioObjectID>(),
                size / size_of::<AudioObjectID>(),
            )
            .to_vec()
        },
        None => Vec::new(),
    }
}

pub(crate) fn get_string(object: AudioObjectID, selector: u32) -> Option<String> {
    // SAFETY: these properties return a +1 retained CFStringRef.
    unsafe {
        let ptr: *mut CFString = get::<*mut CFString>(object, selector, GLOBAL, 0)?;
        let string = CFRetained::from_raw(NonNull::new(ptr)?);
        Some(string.to_string())
    }
}

pub(crate) fn default_output() -> Option<AudioObjectID> {
    // SAFETY: the property is an AudioObjectID.
    unsafe { get::<AudioObjectID>(SYSTEM, kAudioHardwarePropertyDefaultOutputDevice, GLOBAL, 0) }
        .filter(|&d| d != kAudioObjectUnknown)
}

pub(crate) fn device_name(device: AudioObjectID) -> Option<String> {
    get_string(device, kAudioObjectPropertyName)
}

/// Output volume of a device, 0..100. None when the device has no software volume.
pub(crate) fn device_volume(device: AudioObjectID) -> Option<f32> {
    const VIRTUAL_MAIN_VOLUME: u32 = u32::from_be_bytes(*b"vmvc");
    // SAFETY: volume properties are Float32.
    let read = |selector, element| unsafe { get::<f32>(device, selector, OUTPUT, element) };
    let scalar = read(VIRTUAL_MAIN_VOLUME, 0)
        .or_else(|| read(kAudioDevicePropertyVolumeScalar, 0))
        .or_else(|| {
            let l = read(kAudioDevicePropertyVolumeScalar, 1)?;
            let r = read(kAudioDevicePropertyVolumeScalar, 2)?;
            Some((l + r) / 2.0)
        })?;
    Some((scalar * 100.0).clamp(0.0, 100.0))
}

pub(crate) type Listener =
    unsafe extern "C-unwind" fn(AudioObjectID, u32, NonNull<AudioObjectPropertyAddress>, *mut c_void) -> i32;

/// By default the HAL delivers notifications on the main run loop. A null run loop makes it use its
/// own thread, so listeners work whatever the host's main thread is doing.
pub(crate) fn notify_on_own_thread() {
    const RUN_LOOP: u32 = u32::from_be_bytes(*b"rnlp");
    let mut address = address(RUN_LOOP, GLOBAL, 0);
    let mut run_loop: *const c_void = null();
    // SAFETY: the property takes a CFRunLoopRef, which may be null.
    unsafe {
        AudioObjectSetPropertyData(
            SYSTEM,
            NonNull::from(&mut address),
            0,
            null(),
            size_of::<*const c_void>() as u32,
            NonNull::from(&mut run_loop).cast(),
        );
    }
}

pub(crate) fn listen(
    object: AudioObjectID,
    selector: u32,
    scope: u32,
    f: Listener,
    data: *mut c_void,
) -> bool {
    let mut address = address(selector, scope, 0);
    // SAFETY: `data` outlives the listener (it is never freed).
    unsafe { AudioObjectAddPropertyListener(object, NonNull::from(&mut address), Some(f), data) == 0 }
}

pub(crate) fn unlisten(object: AudioObjectID, selector: u32, scope: u32, f: Listener, data: *mut c_void) {
    let mut address = address(selector, scope, 0);
    // SAFETY: same arguments as registration. Fails harmlessly if the object is gone.
    unsafe {
        AudioObjectRemovePropertyListener(object, NonNull::from(&mut address), Some(f), data);
    }
}
