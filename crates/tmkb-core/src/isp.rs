//! Firmware backup and flashing through the SinoWealth ISP bootloader.
//!
//! The Windows app downloads a separate Windows-only updater, so Linux uses
//! the bootloader directly. Protocol ported from sinowealth-kb-tool
//! (https://github.com/carlossless/sinowealth-kb-tool), MIT License,
//! Copyright 2023 Karolis Stasaitis.
//!
//! Flow: normal device gets `[5, 0x75, 0, 0, 0, 0]` and re-enumerates as
//! 0603:1020 (or 1021), interface 0, with report 5 (commands) and 6 (pages).

use std::thread::sleep;
use std::time::Duration;

use crate::device::IspDef;
use crate::Error;

pub const ISP_VID: u16 = 0x0603;
pub const ISP_PIDS: [u16; 2] = [0x1020, 0x1021];

const REPORT_CMD: u8 = 0x05;
const REPORT_XFER: u8 = 0x06;
const CMD_ISP_MODE: u8 = 0x75;
const CMD_ENABLE_FIRMWARE: u8 = 0x55;
const CMD_INIT_READ: u8 = 0x52;
const CMD_INIT_WRITE: u8 = 0x57;
const CMD_ERASE: u8 = 0x45;
const CMD_REBOOT: u8 = 0x5a;
const XFER_READ: u8 = 0x72;
const XFER_WRITE: u8 = 0x77;

/// Sends the "enter bootloader" command to the keyboard in normal mode.
pub fn enter_isp(dev: &hidapi::HidDevice) -> Result<(), Error> {
    // The keyboard drops off the bus right away, so an error here is normal.
    let _ = dev.send_feature_report(&[REPORT_CMD, CMD_ISP_MODE, 0, 0, 0, 0]);
    Ok(())
}

pub fn find_isp(api: &mut hidapi::HidApi) -> Result<hidapi::HidDevice, Error> {
    for _ in 0..10 {
        sleep(Duration::from_millis(500));
        api.refresh_devices()?;
        if let Some(info) = api
            .device_list()
            .find(|d| d.vendor_id() == ISP_VID && ISP_PIDS.contains(&d.product_id()) && d.interface_number() == 0)
        {
            return Ok(info.open_device(api)?);
        }
    }
    Err(Error::NotFound("bootloader did not appear (0603:1020)".into()))
}

pub struct Isp {
    dev: hidapi::HidDevice,
    spec: IspDef,
}

impl Isp {
    pub fn new(dev: hidapi::HidDevice, spec: IspDef) -> Self {
        Self { dev, spec }
    }

    fn cmd(&self, c: u8, addr: usize) -> Result<(), Error> {
        Ok(self.dev.send_feature_report(&[REPORT_CMD, c, addr as u8, (addr >> 8) as u8, 0, 0])?)
    }

    /// Reads the application area (bootloader excluded).
    pub fn read_firmware(&self, progress: &mut dyn FnMut(usize, usize)) -> Result<Vec<u8>, Error> {
        self.cmd(CMD_ENABLE_FIRMWARE, 0)?;
        let fw = self.read(0, self.spec.firmware_size, progress)?;
        Ok(fw)
    }

    fn read(&self, start: usize, len: usize, progress: &mut dyn FnMut(usize, usize)) -> Result<Vec<u8>, Error> {
        let pages = len / self.spec.page_size;
        self.cmd(CMD_INIT_READ, start)?;
        let mut out = Vec::with_capacity(len);
        for i in 0..pages {
            let mut buf = vec![0u8; self.spec.page_size + 2];
            buf[0] = REPORT_XFER;
            self.dev.get_feature_report(&mut buf)?;
            if buf[1] != XFER_READ {
                return Err(Error::Firmware("bootloader answered with an unexpected page".into()));
            }
            out.extend_from_slice(&buf[2..]);
            progress(i + 1, pages);
        }
        Ok(out)
    }

    /// Erases and writes `fw`, reads it back and compares. Do not call
    /// without the checks in `check_image`.
    pub fn write_firmware(&self, fw: &[u8], progress: &mut dyn FnMut(&str, usize, usize)) -> Result<(), Error> {
        let size = self.spec.firmware_size;
        check_image(fw, &self.spec)?;
        let mut image = fw.to_vec();
        // Reset vector target goes to <size-4>; the bootloader keeps 0..3 for itself.
        image.copy_within(1..3, size - 4);

        progress("erase", 0, 1);
        self.cmd(CMD_ERASE, 0)?;
        sleep(Duration::from_secs(2));

        let pages = size / self.spec.page_size;
        self.cmd(CMD_INIT_WRITE, 0)?;
        for i in 0..pages {
            let mut buf = vec![REPORT_XFER, XFER_WRITE];
            buf.extend_from_slice(&image[i * self.spec.page_size..(i + 1) * self.spec.page_size]);
            self.dev.send_feature_report(&buf)?;
            progress("write", i + 1, pages);
        }

        image[size - 4..size - 2].fill(0);
        let back = self.read(0, size, &mut |i, n| progress("verify", i, n))?;
        if let Some(pos) = image.iter().zip(&back).position(|(a, b)| a != b) {
            return Err(Error::Firmware(format!("verify failed at 0x{pos:04x}; keyboard stays in bootloader, flash again")));
        }
        self.cmd(CMD_ENABLE_FIRMWARE, 0)?;
        Ok(())
    }

    pub fn reboot(&self) {
        let _ = self.cmd(CMD_REBOOT, 0);
        sleep(Duration::from_secs(2));
    }
}

/// Refuses images that are clearly not a firmware for this flash layout.
pub fn check_image(fw: &[u8], spec: &IspDef) -> Result<(), Error> {
    if fw.len() != spec.firmware_size {
        return Err(Error::Firmware(format!(
            "image is {} bytes, this keyboard needs exactly {}",
            fw.len(),
            spec.firmware_size
        )));
    }
    if fw[0] != 0x02 {
        return Err(Error::Firmware("image does not start with an 8051 LJMP (0x02)".into()));
    }
    let target = u16::from_be_bytes([fw[1], fw[2]]) as usize;
    if target >= spec.firmware_size {
        return Err(Error::Firmware("reset vector points outside the firmware area".into()));
    }
    if fw.iter().all(|&b| b == 0xff) || fw.iter().all(|&b| b == 0) {
        return Err(Error::Firmware("image is empty".into()));
    }
    Ok(())
}

/// Reads a .bin, or an Intel HEX file (data records only), into a flat image.
pub fn load_image(path: &std::path::Path, size: usize) -> Result<Vec<u8>, Error> {
    let raw = std::fs::read(path)?;
    let is_hex = path.extension().is_some_and(|e| e.eq_ignore_ascii_case("hex"));
    if !is_hex {
        return Ok(raw);
    }
    let text = String::from_utf8(raw).map_err(|_| Error::Firmware("hex file is not text".into()))?;
    let mut img = vec![0xffu8; size];
    let mut base = 0usize;
    let mut top = 0usize;
    for line in text.lines().map(str::trim).filter(|l| !l.is_empty()) {
        let bytes = line
            .strip_prefix(':')
            .and_then(|h| (0..h.len()).step_by(2).map(|i| u8::from_str_radix(h.get(i..i + 2)?, 16).ok()).collect::<Option<Vec<u8>>>())
            .ok_or_else(|| Error::Firmware("bad hex line".into()))?;
        if bytes.len() < 5 || bytes.iter().fold(0u8, |a, b| a.wrapping_add(*b)) != 0 {
            return Err(Error::Firmware("hex checksum error".into()));
        }
        let n = bytes[0] as usize;
        let addr = u16::from_be_bytes([bytes[1], bytes[2]]) as usize;
        let data = &bytes[4..4 + n];
        match bytes[3] {
            0 => {
                let a = base + addr;
                if a + n > size {
                    return Err(Error::Firmware("hex data outside the firmware area".into()));
                }
                img[a..a + n].copy_from_slice(data);
                top = top.max(a + n);
            }
            1 => break,
            2 => base = (u16::from_be_bytes([data[0], data[1]]) as usize) << 4,
            4 => base = (u16::from_be_bytes([data[0], data[1]]) as usize) << 16,
            _ => {}
        }
    }
    if top == 0 {
        return Err(Error::Firmware("hex file has no data".into()));
    }
    Ok(img)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SPEC: IspDef = IspDef { firmware_size: 61440, bootloader_size: 4096, page_size: 2048 };

    #[test]
    fn image_checks() {
        let mut fw = vec![0u8; 61440];
        assert!(check_image(&fw, &SPEC).is_err());
        fw[0] = 0x02;
        fw[1] = 0x12;
        fw[2] = 0x34;
        assert!(check_image(&fw, &SPEC).is_ok());
        assert!(check_image(&fw[..1000], &SPEC).is_err());
        fw[1] = 0xff;
        assert!(check_image(&fw, &SPEC).is_err());
    }

    #[test]
    fn hex_parse() {
        let dir = std::env::temp_dir().join("tmkb-hex-test.hex");
        std::fs::write(&dir, ":03000000021234B5\n:00000001FF\n").unwrap();
        let img = load_image(&dir, 61440).unwrap();
        assert_eq!(&img[..4], &[0x02, 0x12, 0x34, 0xff]);
    }
}
