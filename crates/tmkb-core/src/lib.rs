//! Protocol, device definitions and firmware tools for TMKB/Kemove keyboards
//! (SinoWealth controllers, Windows app "Kemove DeviceDriver" 2.0.4).

pub mod device;
pub mod g5kb;
pub mod isp;
pub mod keymap;
pub mod lighting;
pub mod macros;
#[cfg(feature = "music")]
pub mod music;
pub mod transport;

use std::sync::Arc;

use device::DeviceDef;
use g5kb::G5kb;
use keymap::{KeyAction, Layer};
use lighting::{Config, LightState, Rgb};
use transport::{HidTransport, LogTransport, Transport};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("HID: {0}")]
    Hid(#[from] hidapi::HidError),
    #[error("{0}")]
    Io(#[from] std::io::Error),
    #[error("invalid argument: {0}")]
    Param(&'static str),
    #[error("device file: {0}")]
    Device(String),
    #[error("not found: {0}")]
    NotFound(String),
    #[error("firmware: {0}")]
    Firmware(String),
}

impl<T: Transport + Sync + ?Sized> Transport for Arc<T> {
    fn set_feature(&self, buf: &[u8]) -> Result<(), Error> {
        (**self).set_feature(buf)
    }
    fn get_feature(&self, buf: &mut [u8]) -> Result<usize, Error> {
        (**self).get_feature(buf)
    }
}

impl Transport for Box<dyn Transport> {
    fn set_feature(&self, buf: &[u8]) -> Result<(), Error> {
        (**self).set_feature(buf)
    }
    fn get_feature(&self, buf: &mut [u8]) -> Result<usize, Error> {
        (**self).get_feature(buf)
    }
}

/// HID nodes that belong to `def` and expose its vendor collection.
pub fn list_paths(api: &hidapi::HidApi, def: &DeviceDef) -> Vec<std::ffi::CString> {
    api.device_list()
        .filter(|d| d.vendor_id() == def.vendor_id && d.product_id() == def.product_id && d.interface_number() == def.interface)
        .map(|d| d.path().to_owned())
        .collect()
}

/// Finds the first connected keyboard among the built-in definitions.
pub fn detect(api: &hidapi::HidApi) -> Option<DeviceDef> {
    device::builtin().into_iter().find(|d| !list_paths(api, d).is_empty())
}

pub struct Keyboard {
    pub def: DeviceDef,
    pub proto: G5kb<Box<dyn Transport>>,
    log: Option<Arc<LogTransport>>,
}

impl Keyboard {
    pub fn open(api: &hidapi::HidApi, def: DeviceDef) -> Result<Self, Error> {
        if def.protocol != "g5kb" {
            return Err(Error::Device(format!("protocol {} is not implemented yet", def.protocol)));
        }
        let path = list_paths(api, &def)
            .into_iter()
            .next()
            .ok_or_else(|| Error::NotFound(format!("{} ({:04x}:{:04x})", def.name, def.vendor_id, def.product_id)))?;
        let dev = api.open_path(&path)?;
        Ok(Self { def, proto: G5kb::new(Box::new(HidTransport::new(dev))), log: None })
    }

    /// Talks to nothing: writes are only logged, reads return zeros.
    pub fn dry_run(def: DeviceDef) -> Self {
        let log = Arc::new(LogTransport::new());
        let mut proto = G5kb::new(Box::new(log.clone()) as Box<dyn Transport>);
        proto.delay = std::time::Duration::ZERO;
        Self { def, proto, log: Some(log) }
    }

    pub fn is_dry_run(&self) -> bool {
        self.log.is_some()
    }

    pub fn config(&self) -> Result<Config, Error> {
        Config::from_bytes(self.proto.get_config()?)
    }

    pub fn light(&self) -> Result<LightState, Error> {
        let c = self.config()?;
        let mode = c.mode();
        let colors = self.proto.get_mode_colors()?;
        Ok(LightState {
            mode,
            brightness: c.brightness(mode),
            speed: c.speed(mode),
            colorful: c.colorful(mode),
            color: lighting::mode_color(&colors, mode).unwrap_or(Rgb::BLACK),
            custom_profile: c.custom_profile(),
        })
    }

    /// Same steps as the DLL's `SetLED`: config table first, then the mode
    /// color when a single color is chosen.
    pub fn set_light(&self, mode: u8, brightness: u8, speed: u8, colorful: bool, color: Rgb) -> Result<(), Error> {
        if brightness > self.def.light.brightness_max || speed > self.def.light.speed_max {
            return Err(Error::Param("brightness or speed above the keyboard's maximum"));
        }
        let mut c = self.config()?;
        c.set_mode(mode, brightness, speed, colorful)?;
        self.proto.set_config(&c.0)?;
        if mode != 0 && !colorful {
            let mut t = self.proto.get_mode_colors()?;
            if lighting::mode_color(&t, mode).is_some_and(|c| c != color) {
                lighting::set_mode_color(&mut t, mode, color);
                std::thread::sleep(std::time::Duration::from_millis(80));
                self.proto.set_mode_colors(&t)?;
            }
        }
        Ok(())
    }

    pub fn set_flag(&self, offset: usize, on: bool) -> Result<(), Error> {
        let mut c = self.config()?;
        c.set_flag(offset, on);
        self.proto.set_config(&c.0)
    }

    pub fn key_colors(&self, profile: u8) -> Result<Vec<Rgb>, Error> {
        Ok(lighting::decode_key_colors(&self.proto.get_key_colors(profile)?))
    }

    /// Stores per-key colors in custom profile `profile` and shows it.
    pub fn set_key_colors(&self, profile: u8, colors: &[Rgb]) -> Result<(), Error> {
        let mut c = self.config()?;
        c.set_custom_profile(profile)?;
        self.proto.set_config(&c.0)?;
        self.proto.set_key_colors(profile, &lighting::encode_key_colors(colors))
    }

    pub fn layer(&self, layer: u8) -> Result<Layer, Error> {
        // Demo mode reads only zeros; show the default map so the Keys page has labels.
        if self.is_dry_run() && layer == 0 {
            return Ok(self.default_layer());
        }
        Ok(Layer::from_bytes(&self.proto.get_matrix(0, layer)?))
    }

    pub fn set_layer(&self, layer: u8, l: &Layer) -> Result<(), Error> {
        if layer >= self.def.layers {
            return Err(Error::Param("layer out of range"));
        }
        self.proto.set_matrix(0, layer, &l.to_bytes())
    }

    /// Changes some keys of layer 0 and keeps the rest.
    pub fn remap(&self, changes: &[(usize, KeyAction)]) -> Result<(), Error> {
        let mut l = self.layer(0)?;
        for (slot, a) in changes {
            l.set(*slot, *a);
        }
        self.set_layer(0, &l)
    }

    /// The layer the Windows app writes on "reset keys".
    pub fn default_layer(&self) -> Layer {
        let mut l = Layer(vec![[0; 4]; g5kb::MATRIX_SLOTS]);
        for k in &self.def.keys {
            l.set(k.slot(), keymap::default_action(k.hid));
        }
        l
    }

    pub fn set_macros(&self, m: &[macros::Macro]) -> Result<(), Error> {
        self.proto.set_macros(&macros::build(m)?)
    }

    pub fn music_frame(&self, colors: &[Rgb]) -> Result<(), Error> {
        self.proto.send_music(&lighting::encode_music_frame(colors))
    }

    /// Packets written so far (dry run only).
    pub fn logged(&self) -> Vec<Vec<u8>> {
        self.log.as_ref().map(|l| l.sets()).unwrap_or_default()
    }
}
