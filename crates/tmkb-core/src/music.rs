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
pub const FRAME: usize = 1024;

/// Turns audio samples into key colors for `def`.
pub struct Spectrum {
    bands: Vec<f32>,
    level: Vec<f32>,
    cols: Vec<(usize, usize, usize)>, // (slot, column, row)
    rows: usize,
    pub gain: f32,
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
        Self { bands, level: vec![0.0; ncol], cols, rows, gain: 1.0 }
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
        for (i, f) in self.bands.iter().enumerate() {
            let m = Self::goertzel(samples, *f) * self.gain * 40.0;
            let v = (1.0 + m).ln().min(1.0);
            // Fast attack, slow fall, like a VU meter.
            self.level[i] = if v > self.level[i] { v } else { self.level[i] * 0.85 };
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

    #[test]
    fn loud_bass_lights_left_column() {
        let def = crate::device::find("tmkb-t63").unwrap();
        let mut sp = Spectrum::new(&def);
        let tone: Vec<f32> = (0..FRAME).map(|i| (2.0 * std::f32::consts::PI * 60.0 * i as f32 / RATE as f32).sin()).collect();
        let out = sp.frame(&tone);
        let esc = def.keys.iter().find(|k| k.label == "Ctrl").unwrap().slot();
        assert_ne!(out[esc], Rgb::BLACK);
        let silent = sp.frame(&vec![0.0; FRAME]);
        assert!(silent.iter().filter(|c| **c != Rgb::BLACK).count() < out.iter().filter(|c| **c != Rgb::BLACK).count());
    }
}
