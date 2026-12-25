//! Realtime-safe buffer mixing: no allocation, no locks, no system calls.

/// One interleaved Float32 buffer. `data` may be null (a disabled stream).
#[derive(Clone, Copy)]
pub(crate) struct Buffer {
    pub data: *mut f32,
    pub channels: usize,
    pub frames: usize,
}

impl Buffer {
    pub const EMPTY: Buffer = Buffer {
        data: std::ptr::null_mut(),
        channels: 0,
        frames: 0,
    };
}

/// Where the tap's channels are read from and written to.
#[derive(Clone, Copy)]
pub(crate) struct Layout {
    /// Channels the tap delivers. They are the last input channels of the device.
    pub tap_channels: usize,
    /// Zero-based output channel for the left and right signal.
    pub left: usize,
    pub right: usize,
}

/// Linear gain ramp, advanced once per frame so changes don't click.
#[derive(Clone, Copy)]
pub(crate) struct Ramp {
    pub current: f32,
    pub step: f32,
}

impl Ramp {
    fn advance(&mut self, target: f32) -> f32 {
        if self.current < target {
            self.current = (self.current + self.step).min(target);
        } else if self.current > target {
            self.current = (self.current - self.step).max(target);
        }
        self.current
    }
}

/// Finds input channel `index`, counting across all buffers.
/// Returns (first sample, stride, frames).
fn channel(buffers: &[Buffer], mut index: usize) -> Option<(*const f32, usize, usize)> {
    for b in buffers {
        if index < b.channels {
            if b.data.is_null() {
                return None;
            }
            // SAFETY: index < channels, so this is inside the first frame.
            return Some((unsafe { b.data.add(index) }, b.channels, b.frames));
        }
        index -= b.channels;
    }
    None
}

/// Writes the tapped stereo signal times the gain to the outputs; all other samples are zeroed.
///
/// # Safety
/// Every non-null buffer must hold `channels * frames` samples, and outputs must not alias inputs.
pub(crate) unsafe fn render(
    inputs: &[Buffer],
    outputs: &[Buffer],
    layout: Layout,
    ramp: &mut Ramp,
    target: f32,
) {
    let total: usize = inputs.iter().map(|b| b.channels).sum();
    let (left, right) = if layout.tap_channels > 0 && total >= layout.tap_channels {
        let first = total - layout.tap_channels;
        let right = if layout.tap_channels > 1 { first + 1 } else { first };
        (channel(inputs, first), channel(inputs, right))
    } else {
        (None, None)
    };
    let out_channels: usize = outputs.iter().map(|b| b.channels).sum();
    let frames = outputs
        .iter()
        .filter(|b| !b.data.is_null())
        .map(|b| b.frames)
        .max()
        .unwrap_or(0);

    let read = |c: Option<(*const f32, usize, usize)>, frame: usize| match c {
        Some((ptr, stride, n)) if frame < n => unsafe { *ptr.add(frame * stride) },
        _ => 0.0,
    };

    for frame in 0..frames {
        let gain = ramp.advance(target);
        let l = read(left, frame) * gain;
        let r = read(right, frame) * gain;
        let mut index = 0;
        for b in outputs {
            if !b.data.is_null() && frame < b.frames {
                for c in 0..b.channels {
                    let n = index + c;
                    let sample = if out_channels == 1 {
                        (l + r) * 0.5
                    } else if n == layout.left {
                        l
                    } else if n == layout.right {
                        r
                    } else {
                        0.0
                    };
                    *b.data.add(frame * b.channels + c) = sample;
                }
            }
            index += b.channels;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn buf(v: &mut [f32], channels: usize) -> Buffer {
        Buffer {
            data: v.as_mut_ptr(),
            channels,
            frames: v.len() / channels,
        }
    }

    const STEREO: Layout = Layout {
        tap_channels: 2,
        left: 0,
        right: 1,
    };

    fn run(inputs: &[Buffer], outputs: &[Buffer], layout: Layout, gain: f32) {
        let mut ramp = Ramp {
            current: gain,
            step: 1.0,
        };
        unsafe { render(inputs, outputs, layout, &mut ramp, gain) }
    }

    #[test]
    fn stereo_passthrough_with_gain() {
        let mut i = vec![1.0, -1.0, 0.5, -0.5];
        let mut o = vec![9.0; 4];
        run(&[buf(&mut i, 2)], &[buf(&mut o, 2)], STEREO, 0.5);
        assert_eq!(o, [0.5, -0.5, 0.25, -0.25]);
    }

    #[test]
    fn tap_is_the_last_input_channels() {
        let mut mic = vec![7.0, 7.0];
        let mut tap = vec![1.0, 2.0, 3.0, 4.0];
        let mut o = vec![0.0; 4];
        run(
            &[buf(&mut mic, 1), buf(&mut tap, 2)],
            &[buf(&mut o, 2)],
            STEREO,
            1.0,
        );
        assert_eq!(o, [1.0, 2.0, 3.0, 4.0]);
    }

    #[test]
    fn disabled_leading_stream_is_skipped() {
        let mic = Buffer {
            data: std::ptr::null_mut(),
            channels: 1,
            frames: 0,
        };
        let mut tap = vec![1.0, 2.0];
        let mut o = vec![0.0; 2];
        run(&[mic, buf(&mut tap, 2)], &[buf(&mut o, 2)], STEREO, 1.0);
        assert_eq!(o, [1.0, 2.0]);
    }

    #[test]
    fn non_interleaved_output_and_preferred_pair() {
        let mut i = vec![1.0, 2.0, 3.0, 4.0];
        let mut o: Vec<Vec<f32>> = vec![vec![9.0; 2]; 4];
        let outs: Vec<Buffer> = o.iter_mut().map(|v| buf(v, 1)).collect();
        run(
            &[buf(&mut i, 2)],
            &outs,
            Layout {
                tap_channels: 2,
                left: 2,
                right: 3,
            },
            1.0,
        );
        assert_eq!(o, [[0.0, 0.0], [0.0, 0.0], [1.0, 3.0], [2.0, 4.0]]);
    }

    #[test]
    fn mono_output_averages() {
        let mut i = vec![1.0, 0.0];
        let mut o = vec![0.0];
        run(&[buf(&mut i, 2)], &[buf(&mut o, 1)], STEREO, 1.0);
        assert_eq!(o, [0.5]);
    }

    #[test]
    fn missing_or_short_input_is_silence() {
        let mut o = vec![9.0; 4];
        run(&[], &[buf(&mut o, 2)], STEREO, 1.0);
        assert_eq!(o, [0.0; 4]);
        let mut i = vec![1.0, 1.0];
        let mut o = vec![9.0; 4];
        run(&[buf(&mut i, 2)], &[buf(&mut o, 2)], STEREO, 1.0);
        assert_eq!(o, [1.0, 1.0, 0.0, 0.0]);
    }

    #[test]
    fn mute_is_silent() {
        let mut i = vec![1.0; 4];
        let mut o = vec![9.0; 4];
        run(&[buf(&mut i, 2)], &[buf(&mut o, 2)], STEREO, 0.0);
        assert_eq!(o, [0.0; 4]);
    }

    #[test]
    fn ramp_moves_per_frame_and_stops_at_target() {
        let mut i = vec![1.0; 12];
        let mut o = vec![0.0; 12];
        let mut ramp = Ramp {
            current: 1.0,
            step: 0.25,
        };
        unsafe { render(&[buf(&mut i, 2)], &[buf(&mut o, 2)], STEREO, &mut ramp, 0.25) };
        assert_eq!(
            o,
            [0.75, 0.75, 0.5, 0.5, 0.25, 0.25, 0.25, 0.25, 0.25, 0.25, 0.25, 0.25]
        );
        assert_eq!(ramp.current, 0.25);
    }
}
