//! Music mode: the Windows app listens to the default output ("loopback")
//! and streams per-key colors. Here the default sink's monitor is read
//! through the PulseAudio API (works with PipeWire too) and turned into a
//! spectrum: one band per keyboard column, bar height on the rows.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use crate::device::DeviceDef;
use crate::g5kb::MATRIX_SLOTS;
use crate::lighting::Rgb;
use crate::Error;

pub const RATE: u32 = 44_100;
/// 2048 samples at 44.1 kHz is about 21 frames a second. The keyboard could
/// take frames much faster; this rate was chosen to keep USB traffic low.
pub const FRAME: usize = 2048;

/// The running peak falls by this much each frame (half-life about 3 s), so
/// the bars follow the song's own loudness, not the volume setting.
const PEAK_DECAY: f32 = 0.99;
/// Below this the input counts as silence and every key goes dark.
const NOISE_FLOOR: f32 = 1e-4;
/// Log compression: `ln(1 + k x) / ln(1 + k)` maps 0..1 onto 0..1.
const COMPRESS: f32 = 20.0;

/// Turns audio samples into key colors for `def`.
pub struct Spectrum {
    bands: Vec<f32>,
    level: Vec<f32>,
    cols: Vec<(usize, usize, usize)>, // (slot, column, row)
    rows: usize,
    peak: f32,
}

impl Spectrum {
    pub fn new(def: &DeviceDef) -> Self {
        let cols: Vec<_> = def
            .keys
            .iter()
            .map(|k| (k.slot(), (k.x + k.w / 2.0) as usize, k.y as usize))
            .collect();
        let ncol = cols.iter().map(|c| c.1).max().unwrap_or(0) + 1;
        let rows = cols.iter().map(|c| c.2).max().unwrap_or(0) + 1;
        // Log-spaced band centres from 60 Hz to 12 kHz.
        let bands = (0..ncol)
            .map(|i| 60.0 * (12_000.0f32 / 60.0).powf(i as f32 / (ncol.max(2) - 1) as f32))
            .collect();
        Self { bands, level: vec![0.0; ncol], cols, rows, peak: 0.0 }
    }

    fn goertzel(samples: &[f32], freq: f32) -> f32 {
        let w = 2.0 * std::f32::consts::PI * freq / RATE as f32;
        let c = 2.0 * w.cos();
        let (mut s1, mut s2) = (0.0f32, 0.0f32);
        for &x in samples {
            let s = x + c * s1 - s2;
            s2 = s1;
            s1 = s;
        }
        (s1 * s1 + s2 * s2 - c * s1 * s2).max(0.0).sqrt() / samples.len() as f32
    }

    pub fn frame(&mut self, samples: &[f32]) -> Vec<Rgb> {
        let mags: Vec<f32> = self.bands.iter().map(|f| Self::goertzel(samples, *f)).collect();
        let loudest = mags.iter().copied().fold(0.0, f32::max);
        self.peak = (self.peak * PEAK_DECAY).max(loudest);
        let scale = self.peak.max(NOISE_FLOOR);
        for (level, m) in self.level.iter_mut().zip(mags) {
            let v = (1.0 + COMPRESS * m / scale).ln() / (1.0 + COMPRESS).ln();
            // Fast attack, slow fall, like a VU meter.
            *level = if v > *level { v } else { *level * 0.85 };
        }
        let mut out = vec![Rgb::BLACK; MATRIX_SLOTS];
        for &(slot, col, row) in &self.cols {
            let height = self.level[col] * self.rows as f32;
            let from_bottom = (self.rows - 1 - row) as f32;
            if height > from_bottom {
                out[slot] = bar_color(from_bottom / (self.rows - 1).max(1) as f32);
            }
        }
        out
    }
}

/// Green at the bottom, yellow in the middle, red at the top.
fn bar_color(t: f32) -> Rgb {
    let t = t.clamp(0.0, 1.0);
    if t < 0.5 {
        Rgb { r: (t * 2.0 * 255.0) as u8, g: 255, b: 0 }
    } else {
        Rgb { r: 255, g: ((1.0 - t) * 2.0 * 255.0) as u8, b: 0 }
    }
}

/// Reads the monitor of the default output and calls `sink` once per frame
/// until `stop` is set.
pub fn capture(stop: Arc<AtomicBool>, mut sink: impl FnMut(&[f32]) -> Result<(), Error>) -> Result<(), Error> {
    use libpulse_binding::sample::{Format, Spec};
    use libpulse_binding::stream::Direction;
    use libpulse_simple_binding::Simple;

    let spec = Spec { format: Format::F32le, channels: 1, rate: RATE };
    let s = Simple::new(None, "tmkb", Direction::Record, Some("@DEFAULT_MONITOR@"), "music mode", &spec, None, None)
        .map_err(|e| Error::Device(format!("audio: {e}")))?;
    let mut buf = vec![0u8; FRAME * 4];
    let mut samples = vec![0f32; FRAME];
    while !stop.load(Ordering::Relaxed) {
        s.read(&mut buf).map_err(|e| Error::Device(format!("audio: {e}")))?;
        for (i, c) in buf.chunks_exact(4).enumerate() {
            samples[i] = f32::from_le_bytes(c.try_into().unwrap());
        }
        sink(&samples)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(freq: f32, amp: f32) -> Vec<f32> {
        (0..FRAME).map(|i| amp * (2.0 * std::f32::consts::PI * freq * i as f32 / RATE as f32).sin()).collect()
    }

    fn lit(out: &[Rgb]) -> usize {
        out.iter().filter(|c| **c != Rgb::BLACK).count()
    }

    #[test]
    fn loud_bass_lights_left_column() {
        let def = crate::device::find("tmkb-t63").unwrap();
        let mut sp = Spectrum::new(&def);
        let out = sp.frame(&tone(60.0, 1.0));
        let ctrl = def.keys.iter().find(|k| k.label == "Ctrl").unwrap().slot();
        assert_ne!(out[ctrl], Rgb::BLACK);
        // The bars fall slowly, so give them a few silent frames.
        let mut silent = Vec::new();
        for _ in 0..5 {
            silent = sp.frame(&vec![0.0; FRAME]);
        }
        assert!(lit(&silent) < lit(&out));
    }

    #[test]
    fn volume_does_not_change_output() {
        let def = crate::device::find("tmkb-t63").unwrap();
        let loud = Spectrum::new(&def).frame(&tone(440.0, 1.0));
        let quiet = Spectrum::new(&def).frame(&tone(440.0, 0.02));
        assert!(lit(&loud) > 0);
        assert_eq!(loud, quiet);
    }

    #[test]
    fn silence_is_dark() {
        let def = crate::device::find("tmkb-t63").unwrap();
        assert_eq!(lit(&Spectrum::new(&def).frame(&vec![0.0; FRAME])), 0);
    }
}
