//! One tapped app: process tap, private aggregate device and IOProc.

use crate::hal::{self, GLOBAL, INPUT, OUTPUT};
use crate::mix::{self, Buffer, Layout, Ramp};
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::AllocAnyThread;
use objc2_core_audio::*;
use objc2_core_audio_types::*;
use objc2_core_foundation::CFDictionary;
use objc2_foundation::{NSArray, NSDictionary, NSNumber, NSString, NSUUID};
use std::cell::UnsafeCell;
use std::ffi::{c_void, CStr};
use std::ptr::NonNull;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::time::{Duration, Instant};

const MAX_BUFFERS: usize = 64;
const RAMP_SECONDS: f64 = 0.02;

/// Shared with the IOProc.
struct Context {
    target: AtomicU32,
    calls: AtomicU64,
    /// Touched only by the IOProc.
    ramp: UnsafeCell<Ramp>,
    layout: Layout,
    /// Set when the buffers can't be handled; the output stays silent and the tap is torn down.
    unusable: AtomicBool,
}

/// What the output looked like when the tap was built. A change means rebuild.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct OutputSignature {
    pub device: AudioObjectID,
    uid: String,
    rate: u64,
    channels: usize,
}

impl OutputSignature {
    pub fn current() -> Option<Self> {
        let device = hal::default_output()?;
        let uid = hal::get_string(device, kAudioDevicePropertyDeviceUID)?;
        // SAFETY: the nominal sample rate is a Float64.
        let rate = unsafe { hal::get::<f64>(device, kAudioDevicePropertyNominalSampleRate, GLOBAL, 0) }?;
        let channels = stream_formats(device, OUTPUT)
            .iter()
            .map(|f| f.mChannelsPerFrame as usize)
            .sum();
        Some(Self {
            device,
            uid,
            rate: rate.to_bits(),
            channels,
        })
    }
}

fn stream_formats(device: AudioObjectID, scope: u32) -> Vec<AudioStreamBasicDescription> {
    hal::object_list(device, kAudioDevicePropertyStreams, scope)
        .into_iter()
        // SAFETY: the virtual format is an AudioStreamBasicDescription.
        .filter_map(|s| unsafe { hal::get(s, kAudioStreamPropertyVirtualFormat, GLOBAL, 0) })
        .collect()
}

fn is_float32(f: &AudioStreamBasicDescription) -> bool {
    f.mFormatID == kAudioFormatLinearPCM
        && f.mBitsPerChannel == 32
        && f.mFormatFlags & kAudioFormatFlagIsFloat != 0
        && f.mFormatFlags & kAudioFormatFlagIsBigEndian == 0
}

type CreateTap = unsafe extern "C" fn(*const CATapDescription, *mut AudioObjectID) -> i32;
type DestroyTap = unsafe extern "C" fn(AudioObjectID) -> i32;

fn symbol(name: &CStr) -> Option<*mut c_void> {
    // SAFETY: looks a symbol up in the already loaded images.
    let ptr = unsafe { libc::dlsym(libc::RTLD_DEFAULT, name.as_ptr()) };
    (!ptr.is_null()).then_some(ptr)
}

/// Process taps exist from macOS 14.2.
pub(crate) fn supported() -> bool {
    symbol(c"AudioHardwareCreateProcessTap").is_some() && symbol(c"AudioHardwareDestroyProcessTap").is_some()
}

pub(crate) struct Tap {
    tap: AudioObjectID,
    aggregate: AudioObjectID,
    proc_id: AudioDeviceIOProcID,
    context: *mut Context,
    pub objects: Vec<u32>,
    pub output: OutputSignature,
}

fn key(k: &CStr) -> Retained<NSString> {
    NSString::from_str(&k.to_string_lossy())
}

fn dict(entries: &[(&CStr, &AnyObject)]) -> Retained<NSDictionary<NSString, AnyObject>> {
    let keys: Vec<_> = entries.iter().map(|(k, _)| key(k)).collect();
    let keys: Vec<&NSString> = keys.iter().map(|k| &**k).collect();
    let values: Vec<&AnyObject> = entries.iter().map(|(_, v)| *v).collect();
    NSDictionary::from_slices(&keys, &values)
}

fn audio_error(step: &str, status: i32) -> String {
    format!(
        "Couldn't {step} (Core Audio error {status}). The app's sound was left unchanged. If this keeps happening, check that Insideout is allowed in System Settings > Privacy & Security > Screen & System Audio Recording."
    )
}

impl Tap {
    /// Builds and starts the chain. On error everything created so far is destroyed by `Drop`.
    pub fn new(
        objects: &[u32],
        output: OutputSignature,
        start_gain: f32,
        target: f32,
    ) -> Result<Self, String> {
        let create: CreateTap = match symbol(c"AudioHardwareCreateProcessTap") {
            // SAFETY: signature from AudioHardwareTapping.h.
            Some(p) => unsafe { std::mem::transmute::<*mut c_void, CreateTap>(p) },
            None => return Err("Per-app volume needs macOS 14.2 or later.".into()),
        };
        let mut this = Tap {
            tap: kAudioObjectUnknown,
            aggregate: kAudioObjectUnknown,
            proc_id: None,
            context: std::ptr::null_mut(),
            objects: objects.to_vec(),
            output,
        };

        let numbers: Vec<_> = objects.iter().map(|&o| NSNumber::new_u32(o)).collect();
        let processes = NSArray::from_retained_slice(&numbers);
        let uuid = NSUUID::new();
        // SAFETY: plain CATapDescription setup as declared in CATapDescription.h.
        let description = unsafe {
            let d = CATapDescription::initStereoMixdownOfProcesses(CATapDescription::alloc(), &processes);
            d.setUUID(&uuid);
            d.setName(&NSString::from_str("Insideout volume"));
            d.setPrivate(true);
            d.setMuteBehavior(CATapMuteBehavior::MutedWhenTapped);
            d
        };
        // SAFETY: valid description and out pointer.
        let status = unsafe { create(&*description, &mut this.tap) };
        if status != 0 || this.tap == kAudioObjectUnknown {
            return Err(audio_error("capture this app's sound", status));
        }

        // SAFETY: the tap format is an AudioStreamBasicDescription.
        let format =
            unsafe { hal::get::<AudioStreamBasicDescription>(this.tap, kAudioTapPropertyFormat, GLOBAL, 0) }
                .ok_or_else(|| audio_error("read the captured audio format", 0))?;
        if !is_float32(&format) || format.mChannelsPerFrame == 0 {
            return Err(
                "This app's audio uses a format Insideout can't adjust. Its sound was left unchanged.".into(),
            );
        }
        let tap_channels = format.mChannelsPerFrame as usize;

        let uid = NSString::from_str(&this.output.uid);
        let aggregate_uid = NSString::from_str(&format!("insideout.volume.{}", uuid.UUIDString()));
        let tap_uid = uuid.UUIDString();
        let name = NSString::from_str("Insideout volume");
        let yes = NSNumber::new_i32(1);
        let no = NSNumber::new_i32(0);
        let sub_device = dict(&[(kAudioSubDeviceUIDKey, &uid)]);
        let sub_tap = dict(&[
            (kAudioSubTapUIDKey, &tap_uid),
            (kAudioSubTapDriftCompensationKey, &yes),
        ]);
        let sub_devices = NSArray::from_retained_slice(&[sub_device]);
        let taps = NSArray::from_retained_slice(&[sub_tap]);
        let composition = dict(&[
            (kAudioAggregateDeviceUIDKey, &aggregate_uid),
            (kAudioAggregateDeviceNameKey, &name),
            (kAudioAggregateDeviceIsPrivateKey, &yes),
            (kAudioAggregateDeviceIsStackedKey, &no),
            (kAudioAggregateDeviceMainSubDeviceKey, &uid),
            (kAudioAggregateDeviceSubDeviceListKey, &sub_devices),
            (kAudioAggregateDeviceTapListKey, &taps),
        ]);
        // SAFETY: NSDictionary is toll-free bridged to CFDictionary.
        let status = unsafe {
            let cf = &*(Retained::as_ptr(&composition).cast::<CFDictionary>());
            AudioHardwareCreateAggregateDevice(cf, NonNull::from(&mut this.aggregate))
        };
        if status != 0 || this.aggregate == kAudioObjectUnknown {
            return Err(audio_error("set up the audio path", status));
        }

        // The aggregate's streams appear shortly after creation.
        let deadline = Instant::now() + Duration::from_secs(1);
        let (inputs, outputs) = loop {
            let inputs = stream_formats(this.aggregate, INPUT);
            let outputs = stream_formats(this.aggregate, OUTPUT);
            let input_channels: usize = inputs.iter().map(|f| f.mChannelsPerFrame as usize).sum();
            if input_channels >= tap_channels && !outputs.is_empty() {
                break (inputs, outputs);
            }
            if Instant::now() >= deadline {
                return Err(audio_error("open the audio path", 0));
            }
            std::thread::sleep(Duration::from_millis(20));
        };
        if !inputs.iter().chain(&outputs).all(is_float32)
            || inputs.len() > MAX_BUFFERS
            || outputs.len() > MAX_BUFFERS
        {
            return Err("The current output device uses a format Insideout can't adjust. The app's sound was left unchanged.".into());
        }

        // SAFETY: the preferred stereo pair is two UInt32 channel numbers, starting at 1.
        let pair = unsafe {
            hal::get::<[u32; 2]>(
                this.output.device,
                kAudioDevicePropertyPreferredChannelsForStereo,
                OUTPUT,
                0,
            )
        };
        let out_channels: usize = outputs.iter().map(|f| f.mChannelsPerFrame as usize).sum();
        let (left, right) = match pair {
            Some([l, r]) if l >= 1 && r >= 1 && l != r && (l.max(r) as usize) <= out_channels => {
                (l as usize - 1, r as usize - 1)
            }
            _ => (0, 1),
        };

        let rate = f64::from_bits(this.output.rate).max(8000.0);
        this.context = Box::into_raw(Box::new(Context {
            target: AtomicU32::new(target.to_bits()),
            calls: AtomicU64::new(0),
            ramp: UnsafeCell::new(Ramp {
                current: start_gain,
                step: (1.0 / (rate * RAMP_SECONDS)) as f32,
            }),
            layout: Layout {
                tap_channels,
                left,
                right,
            },
            unusable: AtomicBool::new(false),
        }));

        // SAFETY: the context outlives the IOProc (see Drop).
        let status = unsafe {
            AudioDeviceCreateIOProcID(
                this.aggregate,
                Some(io_proc),
                this.context.cast(),
                NonNull::from(&mut this.proc_id),
            )
        };
        if status != 0 || this.proc_id.is_none() {
            return Err(audio_error("start the audio path", status));
        }
        this.use_only_tap_inputs(&inputs, tap_channels);

        // SAFETY: valid device and IOProc.
        let status = unsafe { AudioDeviceStart(this.aggregate, this.proc_id) };
        if status != 0 {
            return Err(audio_error("start playback", status));
        }

        // The app is muted only while the tap is being read, so make sure we really are reading it.
        let deadline = Instant::now() + Duration::from_millis(1500);
        while this.calls() == 0 {
            if Instant::now() >= deadline {
                return Err(audio_error("start playback", 0));
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        if !this.healthy() {
            return Err(
                "The current output device can't be adjusted. The app's sound was left unchanged.".into(),
            );
        }
        Ok(this)
    }

    /// Turns off the output device's own inputs (a microphone, say) so they are never opened.
    fn use_only_tap_inputs(&self, inputs: &[AudioStreamBasicDescription], tap_channels: usize) {
        let mut channels = 0;
        let mut first_tap_stream = inputs.len();
        while first_tap_stream > 0 && channels < tap_channels {
            first_tap_stream -= 1;
            channels += inputs[first_tap_stream].mChannelsPerFrame as usize;
        }
        if first_tap_stream == 0 {
            return;
        }
        let Some(proc_id) = self.proc_id else { return };
        // Layout of AudioHardwareIOProcStreamUsage: pointer, count, then one UInt32 per stream.
        let header = std::mem::size_of::<*const c_void>() + 4;
        let size = header + 4 * inputs.len();
        let mut data = vec![0u64; size.div_ceil(8)];
        let mut address = hal::address(kAudioDevicePropertyIOProcStreamUsage, INPUT, 0);
        // SAFETY: `data` is aligned and large enough for the struct with inputs.len() flags.
        unsafe {
            let base = data.as_mut_ptr().cast::<u8>();
            base.cast::<usize>().write(proc_id as usize);
            base.add(header - 4).cast::<u32>().write(inputs.len() as u32);
            for i in 0..inputs.len() {
                base.add(header + 4 * i)
                    .cast::<u32>()
                    .write(u32::from(i >= first_tap_stream));
            }
            AudioObjectSetPropertyData(
                self.aggregate,
                NonNull::from(&mut address),
                0,
                std::ptr::null(),
                size as u32,
                NonNull::new_unchecked(base.cast::<c_void>()),
            );
        }
    }

    fn context(&self) -> Option<&Context> {
        // SAFETY: valid until Drop; the shared fields are atomics.
        unsafe { self.context.as_ref() }
    }

    pub fn set_gain(&self, gain: f32) {
        if let Some(c) = self.context() {
            c.target.store(gain.to_bits(), Ordering::Relaxed);
        }
    }

    pub fn gain(&self) -> f32 {
        self.context()
            .map_or(1.0, |c| f32::from_bits(c.target.load(Ordering::Relaxed)))
    }

    /// Number of IOProc callbacks so far.
    pub fn calls(&self) -> u64 {
        self.context().map_or(0, |c| c.calls.load(Ordering::Relaxed))
    }

    pub fn healthy(&self) -> bool {
        self.context()
            .is_some_and(|c| !c.unusable.load(Ordering::Relaxed))
    }
}

impl Drop for Tap {
    fn drop(&mut self) {
        // SAFETY: each object is destroyed once, in reverse order of creation.
        unsafe {
            let mut proc_gone = true;
            if self.proc_id.is_some() {
                AudioDeviceStop(self.aggregate, self.proc_id);
                let status = AudioDeviceDestroyIOProcID(self.aggregate, self.proc_id);
                proc_gone = status == 0;
            }
            if self.aggregate != kAudioObjectUnknown {
                proc_gone |= AudioHardwareDestroyAggregateDevice(self.aggregate) == 0;
            }
            if self.tap != kAudioObjectUnknown {
                if let Some(p) = symbol(c"AudioHardwareDestroyProcessTap") {
                    std::mem::transmute::<*mut c_void, DestroyTap>(p)(self.tap);
                }
            }
            // If the IOProc could still be registered, leak the context rather than free it.
            if proc_gone && !self.context.is_null() {
                drop(Box::from_raw(self.context));
            }
        }
    }
}

/// Collects a buffer list into a stack array. Returns None if it can't be represented.
unsafe fn collect(list: NonNull<AudioBufferList>, out: &mut [Buffer; MAX_BUFFERS]) -> Option<usize> {
    let list = list.as_ptr();
    let count = (*list).mNumberBuffers as usize;
    if count > MAX_BUFFERS {
        return None;
    }
    let first = std::ptr::addr_of!((*list).mBuffers).cast::<AudioBuffer>();
    for (i, slot) in out.iter_mut().enumerate().take(count) {
        let b = &*first.add(i);
        let channels = b.mNumberChannels as usize;
        let frames = (b.mDataByteSize as usize).checked_div(channels * 4).unwrap_or(0);
        *slot = Buffer {
            data: b.mData.cast(),
            channels,
            frames,
        };
    }
    Some(count)
}

/// Realtime thread: no locks, no allocation, no Objective-C.
unsafe extern "C-unwind" fn io_proc(
    _device: AudioObjectID,
    _now: NonNull<AudioTimeStamp>,
    input: NonNull<AudioBufferList>,
    _input_time: NonNull<AudioTimeStamp>,
    output: NonNull<AudioBufferList>,
    _output_time: NonNull<AudioTimeStamp>,
    client: *mut c_void,
) -> i32 {
    let Some(context) = client.cast::<Context>().as_ref() else {
        return 0;
    };
    let mut inputs = [Buffer::EMPTY; MAX_BUFFERS];
    let mut outputs = [Buffer::EMPTY; MAX_BUFFERS];
    match (collect(input, &mut inputs), collect(output, &mut outputs)) {
        (Some(i), Some(o)) => {
            let target = f32::from_bits(context.target.load(Ordering::Relaxed));
            mix::render(
                &inputs[..i],
                &outputs[..o],
                context.layout,
                &mut *context.ramp.get(),
                target,
            );
        }
        _ => context.unusable.store(true, Ordering::Relaxed),
    }
    context.calls.fetch_add(1, Ordering::Relaxed);
    0
}
