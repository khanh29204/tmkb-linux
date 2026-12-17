//! "G5KB" protocol (KBAccess.dll `CDrvG5KB`): every transfer is a 520-byte
//! feature report with ID 6 on the vendor collection (usage page 0xFF00, usage 1).
//!
//! Packet: `[0x06, op, a, b, pages, page_index, len_lo, len_hi, data[512]]`.
//! A write uses the plain command number as `op`; a read uses `0x80 | cmd`,
//! sends the header and then reads the same report back, data at offset 8.

use std::thread::sleep;
use std::time::Duration;

use crate::transport::Transport;
use crate::Error;

pub const REPORT_ID: u8 = 0x06;
pub const PACKET_LEN: usize = 0x208;
pub const PAGE: usize = 0x200;

/// Command numbers (write = cmd, read = cmd | 0x80).
pub mod cmd {
    /// Device "password" / ID, 6 bytes, read only (header byte 2 = 1).
    pub const PSD: u8 = 0x02;
    /// Key matrix of one layer: 126 slots x 4 bytes.
    pub const MATRIX: u8 = 0x03;
    /// Config table, 128 bytes (light mode, brightness, speed...).
    pub const CONFIG: u8 = 0x04;
    /// Macro blob, up to 4096 bytes.
    pub const MACRO: u8 = 0x05;
    /// Per-key colors of one custom light profile: R[126] G[126] B[126].
    pub const KEY_COLORS: u8 = 0x06;
    /// Music mode stream, write only.
    pub const MUSIC: u8 = 0x08;
    /// Color of each light mode: 20 modes x 21 bytes.
    pub const MODE_COLORS: u8 = 0x0a;
}

pub const MATRIX_SLOTS: usize = 126;
pub const MATRIX_LEN: usize = MATRIX_SLOTS * 4; // 0x1f8
pub const CONFIG_LEN: usize = 0x80;
pub const MACRO_MAX: usize = 0x1000;
pub const KEY_COLORS_LEN: usize = MATRIX_SLOTS * 3; // 0x17a
pub const MODE_COLORS_LEN: usize = 0x1a4;
pub const MODE_COLOR_STRIDE: usize = 0x15;
pub const PSD_LEN: usize = 6;

pub struct G5kb<T: Transport> {
    t: T,
    /// `SetMultiBoard` in the DLL. The Windows app turns it on right after
    /// opening every G5KB keyboard, so it is on by default.
    pub multiboard: bool,
    /// Pause before each packet; the DLL uses 20 ms (7 ms for music).
    pub delay: Duration,
}

impl<T: Transport> G5kb<T> {
    pub fn new(t: T) -> Self {
        Self { t, multiboard: true, delay: Duration::from_millis(20) }
    }

    pub fn transport(&self) -> &T {
        &self.t
    }

    fn args(&self, arg: u8) -> (u8, u8) {
        if self.multiboard {
            (arg & 0x0f, (arg >> 4) & 0x03)
        } else {
            (arg, 0)
        }
    }

    fn pages(len: usize) -> usize {
        len.div_ceil(PAGE)
    }

    fn header(op: u8, a: u8, b: u8, pages: usize, idx: usize, size: usize) -> [u8; PACKET_LEN] {
        let mut p = [0u8; PACKET_LEN];
        p[0] = REPORT_ID;
        p[1] = op;
        p[2] = a;
        p[3] = b;
        p[4] = pages as u8;
        p[5] = idx as u8;
        p[6] = size as u8;
        p[7] = (size >> 8) as u8;
        p
    }

    fn set(&self, p: &[u8]) -> Result<(), Error> {
        // The DLL tries three times, 50 ms apart.
        let mut last = None;
        for _ in 0..3 {
            match self.t.set_feature(p) {
                Ok(()) => return Ok(()),
                Err(e) => {
                    last = Some(e);
                    sleep(Duration::from_millis(50));
                }
            }
        }
        Err(last.unwrap())
    }

    fn pause(&self, d: Duration) {
        if !d.is_zero() {
            sleep(d);
        }
    }

    /// Writes `data` with command `cmd` (pages of 512 bytes).
    pub fn write(&self, cmd: u8, arg: u8, data: &[u8], delay: Duration) -> Result<(), Error> {
        if data.is_empty() {
            return Err(Error::Param("empty write"));
        }
        let (a, b) = self.args(arg);
        let pages = Self::pages(data.len());
        for (idx, chunk) in data.chunks(PAGE).enumerate() {
            self.pause(delay);
            let mut p = Self::header(cmd, a, b, pages, idx, chunk.len());
            p[8..8 + chunk.len()].copy_from_slice(chunk);
            self.set(&p)?;
        }
        Ok(())
    }

    /// Reads `len` bytes with command `cmd | 0x80`.
    pub fn read(&self, cmd: u8, arg: u8, len: usize) -> Result<Vec<u8>, Error> {
        self.read_raw(cmd | 0x80, self.args(arg), len)
    }

    fn read_raw(&self, op: u8, (a, b): (u8, u8), len: usize) -> Result<Vec<u8>, Error> {
        let pages = Self::pages(len);
        let mut out = Vec::with_capacity(len);
        for idx in 0..pages {
            let size = (len - idx * PAGE).min(PAGE);
            self.pause(self.delay);
            self.set(&Self::header(op, a, b, pages, idx, size))?;
            self.pause(self.delay);
            let mut p = [0u8; PACKET_LEN];
            p[0] = REPORT_ID;
            self.t.get_feature(&mut p)?;
            out.extend_from_slice(&p[8..8 + size]);
        }
        Ok(out)
    }

    pub fn read_psd(&self) -> Result<[u8; PSD_LEN], Error> {
        let v = self.read_raw(0x80 | cmd::PSD, (1, 0), PSD_LEN)?;
        Ok(v.try_into().unwrap())
    }

    fn layer_arg(profile: u8, layer: u8) -> u8 {
        (profile & 3) << 4 | (layer & 0x0f)
    }

    pub fn get_matrix(&self, profile: u8, layer: u8) -> Result<Vec<u8>, Error> {
        let arg = if self.multiboard { Self::layer_arg(profile, layer) } else { layer };
        self.read(cmd::MATRIX, arg, MATRIX_LEN)
    }

    pub fn set_matrix(&self, profile: u8, layer: u8, data: &[u8]) -> Result<(), Error> {
        check_len(data, MATRIX_LEN)?;
        let arg = if self.multiboard { Self::layer_arg(profile, layer) } else { layer };
        self.write(cmd::MATRIX, arg, data, self.delay)
    }

    pub fn get_config(&self) -> Result<Vec<u8>, Error> {
        self.read(cmd::CONFIG, 0, CONFIG_LEN)
    }

    pub fn set_config(&self, data: &[u8]) -> Result<(), Error> {
        check_len(data, CONFIG_LEN)?;
        self.write(cmd::CONFIG, 0, data, self.delay)
    }

    pub fn get_macros(&self, len: usize) -> Result<Vec<u8>, Error> {
        self.read(cmd::MACRO, 0, len.min(MACRO_MAX))
    }

    pub fn set_macros(&self, blob: &[u8]) -> Result<(), Error> {
        if blob.len() > MACRO_MAX {
            return Err(Error::Param("macro data larger than 4096 bytes"));
        }
        self.write(cmd::MACRO, 0, blob, self.delay)
    }

    pub fn get_key_colors(&self, profile: u8) -> Result<Vec<u8>, Error> {
        self.read(cmd::KEY_COLORS, profile, KEY_COLORS_LEN)
    }

    pub fn set_key_colors(&self, profile: u8, data: &[u8]) -> Result<(), Error> {
        check_len(data, KEY_COLORS_LEN)?;
        self.write(cmd::KEY_COLORS, profile, data, self.delay)
    }

    pub fn get_mode_colors(&self) -> Result<Vec<u8>, Error> {
        self.read(cmd::MODE_COLORS, 0, MODE_COLORS_LEN)
    }

    pub fn set_mode_colors(&self, data: &[u8]) -> Result<(), Error> {
        check_len(data, MODE_COLORS_LEN)?;
        self.write(cmd::MODE_COLORS, 0, data, self.delay)
    }

    /// One frame of music mode; the DLL waits 7 ms per packet here.
    pub fn send_music(&self, data: &[u8]) -> Result<(), Error> {
        self.write(cmd::MUSIC, 0, data, self.delay.min(Duration::from_millis(7)))
    }
}

fn check_len(d: &[u8], n: usize) -> Result<(), Error> {
    if d.len() == n {
        Ok(())
    } else {
        Err(Error::Param("wrong buffer size"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::transport::LogTransport;

    fn dev() -> G5kb<LogTransport> {
        let mut d = G5kb::new(LogTransport::new());
        d.delay = Duration::ZERO;
        d
    }

    #[test]
    fn matrix_read_header() {
        let d = dev();
        d.get_matrix(0, 1).unwrap();
        let s = d.transport().sets();
        assert_eq!(s.len(), 1);
        assert_eq!(&s[0][..8], &[6, 0x83, 1, 0, 1, 0, 0xf8, 0x01]);
        assert_eq!(s[0].len(), PACKET_LEN);
    }

    #[test]
    fn macro_write_pages() {
        let d = dev();
        let blob = vec![0xaa; 700];
        d.set_macros(&blob).unwrap();
        let s = d.transport().sets();
        assert_eq!(s.len(), 2);
        assert_eq!(&s[0][..8], &[6, 5, 0, 0, 2, 0, 0x00, 0x02]);
        assert_eq!(&s[1][..8], &[6, 5, 0, 0, 2, 1, 188, 0]);
        assert_eq!(s[1][8 + 187], 0xaa);
        assert_eq!(s[1][8 + 188], 0);
    }

    #[test]
    fn psd_header() {
        let d = dev();
        d.read_psd().unwrap();
        assert_eq!(&d.transport().sets()[0][..8], &[6, 0x82, 1, 0, 1, 0, 6, 0]);
    }

    #[test]
    fn multiboard_args() {
        let mut d = dev();
        d.multiboard = true;
        d.get_matrix(2, 3).unwrap();
        assert_eq!(&d.transport().sets()[0][..4], &[6, 0x83, 3, 2]);
    }
}
