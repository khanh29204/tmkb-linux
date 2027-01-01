//! Keyboard access for the UI: everything the old Tauri commands did, as plain
//! Rust calls. No UI types here, so the pages stay thin.

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver};
use std::sync::{Arc, Mutex, MutexGuard};

use serde::{Deserialize, Serialize};
use tmkb_core::device::{self, DeviceDef};
use tmkb_core::keymap::KeyAction;
use tmkb_core::lighting::{off, LightState, Rgb};
use tmkb_core::macros::Macro;
use tmkb_core::{isp, Keyboard};

pub type Outcome<T> = Result<T, String>;

/// Same folder the Tauri build used (`app_data_dir` of the app id), so saved
/// macro names survive the switch.
const APP_ID: &str = "io.github.khanh29204.tmkb";

/// Locks even after a panic elsewhere, so one bug can't leave every later
/// call stuck on a poisoned lock.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

#[derive(Clone)]
pub struct Status {
    pub demo: bool,
    pub device: DeviceDef,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum KeyLock {
    Win,
    AltTab,
    AltF4,
}

impl KeyLock {
    pub const ALL: [KeyLock; 3] = [KeyLock::Win, KeyLock::AltTab, KeyLock::AltF4];

    fn offset(self) -> usize {
        match self {
            KeyLock::Win => off::DISABLE_WIN,
            KeyLock::AltTab => off::DISABLE_ALT_TAB,
            KeyLock::AltF4 => off::DISABLE_ALT_F4,
        }
    }
}

/// A profile as the Windows app keeps it: on the computer, applied on demand.
#[derive(Serialize, Deserialize)]
struct ProfileFile {
    light: LightState,
    keymap: Vec<KeyAction>,
    key_colors: Vec<Rgb>,
}

/// Firmware tool progress, sent from the worker thread.
pub enum FirmwareUpdate {
    Progress { step: String, done: usize, total: usize },
    /// Finished; `Some(message)` on failure.
    Done(Option<String>),
}

/// Music mode output, sent from the capture thread.
pub enum MusicUpdate {
    Frame(Vec<Rgb>),
    Failed(String),
}

#[derive(Default)]
pub struct Session {
    keyboard: Mutex<Option<Arc<Mutex<Keyboard>>>>,
    music_stop: Mutex<Option<Arc<AtomicBool>>>,
}

impl Session {
    fn keyboard(&self) -> Outcome<Arc<Mutex<Keyboard>>> {
        lock(&self.keyboard).clone().ok_or_else(|| "Keyboard not connected".into())
    }

    /// Runs `action` on the keyboard. A panic comes back as an error message,
    /// so the page shows it instead of freezing.
    fn with<T>(&self, action: impl FnOnce(&Keyboard) -> Result<T, tmkb_core::Error>) -> Outcome<T> {
        let keyboard = self.keyboard()?;
        let guard = lock(&keyboard);
        match catch_unwind(AssertUnwindSafe(|| action(&guard))) {
            Ok(result) => result.map_err(|error| error.to_string()),
            Err(payload) => {
                let text = payload
                    .downcast_ref::<&str>()
                    .copied()
                    .or(payload.downcast_ref::<String>().map(String::as_str))
                    .unwrap_or("panic");
                Err(format!("Internal error: {text}"))
            }
        }
    }

    /// Opens the first supported keyboard. With none plugged in, the app runs
    /// in demo mode: every change is logged and nothing reaches hardware.
    pub fn connect(&self) -> Status {
        self.stop_music();
        let found = hidapi::HidApi::new().ok().and_then(|api| {
            let definition = tmkb_core::detect(&api)?;
            Keyboard::open(&api, definition).ok()
        });
        let keyboard = found.unwrap_or_else(|| Keyboard::dry_run(device::find("tmkb-t63").expect("built-in device")));
        let status = Status { demo: keyboard.is_dry_run(), device: keyboard.def.clone() };
        *lock(&self.keyboard) = Some(Arc::new(Mutex::new(keyboard)));
        status
    }

    pub fn light(&self) -> Outcome<LightState> {
        self.with(|keyboard| keyboard.light())
    }

    pub fn set_light(&self, light: &LightState) -> Outcome<()> {
        self.with(|keyboard| keyboard.set_light(light.mode, light.brightness, light.speed, light.colorful, light.color))
    }

    pub fn key_lock(&self, key_lock: KeyLock) -> Outcome<bool> {
        self.with(|keyboard| Ok(keyboard.config()?.flag(key_lock.offset())))
    }

    pub fn set_key_lock(&self, key_lock: KeyLock, enabled: bool) -> Outcome<()> {
        self.with(|keyboard| keyboard.set_flag(key_lock.offset(), enabled))
    }

    /// Layer 0 actions, indexed by matrix slot.
    pub fn keymap(&self) -> Outcome<Vec<KeyAction>> {
        self.with(|keyboard| {
            let layer = keyboard.layer(0)?;
            Ok((0..layer.0.len()).map(|slot| layer.get(slot)).collect())
        })
    }

    pub fn set_keys(&self, changes: &[(usize, KeyAction)]) -> Outcome<()> {
        self.with(|keyboard| keyboard.remap(changes))
    }

    pub fn reset_keys(&self) -> Outcome<()> {
        self.with(|keyboard| keyboard.set_layer(0, &keyboard.default_layer()))
    }

    pub fn key_colors(&self, profile: u8) -> Outcome<Vec<Rgb>> {
        self.with(|keyboard| keyboard.key_colors(profile))
    }

    pub fn set_key_colors(&self, profile: u8, colors: &[Rgb]) -> Outcome<()> {
        self.with(|keyboard| keyboard.set_key_colors(profile, colors))
    }

    /// The keyboard keeps no macro names, so the list lives on disk too.
    pub fn load_macros(&self) -> Outcome<Vec<Macro>> {
        match std::fs::read(data_file("macros.json")?) {
            Ok(bytes) => serde_json::from_slice(&bytes).map_err(|error| error.to_string()),
            Err(_) => Ok(Vec::new()),
        }
    }

    pub fn save_macros(&self, macros: &[Macro]) -> Outcome<()> {
        self.with(|keyboard| keyboard.set_macros(macros))?;
        let json = serde_json::to_vec_pretty(macros).map_err(|error| error.to_string())?;
        std::fs::write(data_file("macros.json")?, json).map_err(|error| error.to_string())
    }

    pub fn export_profile(&self, path: &Path) -> Outcome<()> {
        let profile = self.with(|keyboard| {
            let light = keyboard.light()?;
            let layer = keyboard.layer(0)?;
            Ok(ProfileFile {
                key_colors: keyboard.key_colors(light.custom_profile.unwrap_or(0))?,
                keymap: (0..layer.0.len()).map(|slot| layer.get(slot)).collect(),
                light,
            })
        })?;
        let json = serde_json::to_vec_pretty(&profile).map_err(|error| error.to_string())?;
        std::fs::write(path, json).map_err(|error| error.to_string())
    }

    pub fn import_profile(&self, path: &Path) -> Outcome<()> {
        let bytes = std::fs::read(path).map_err(|error| error.to_string())?;
        let profile: ProfileFile = serde_json::from_slice(&bytes).map_err(|error| error.to_string())?;
        self.with(|keyboard| {
            let changes: Vec<_> = profile.keymap.into_iter().enumerate().collect();
            keyboard.remap(&changes)?;
            if let Some(custom_profile) = profile.light.custom_profile {
                keyboard.set_key_colors(custom_profile, &profile.key_colors)?;
            }
            let light = profile.light;
            keyboard.set_light(light.mode, light.brightness, light.speed, light.colorful, light.color)
        })
    }

    pub fn stop_music(&self) {
        if let Some(stop) = lock(&self.music_stop).take() {
            stop.store(true, Ordering::Relaxed);
        }
    }

    /// Starts music mode on a capture thread; frames and errors arrive on the
    /// returned channel until `stop_music`.
    pub fn start_music(&self) -> Outcome<Receiver<MusicUpdate>> {
        self.stop_music();
        let keyboard = self.keyboard()?;
        let stop = Arc::new(AtomicBool::new(false));
        *lock(&self.music_stop) = Some(stop.clone());
        let (sender, receiver) = channel();
        std::thread::spawn(move || {
            let mut spectrum = tmkb_core::music::Spectrum::new(&lock(&keyboard).def);
            let result = tmkb_core::music::capture(stop, |samples| {
                let frame = spectrum.frame(samples);
                let _ = sender.send(MusicUpdate::Frame(frame.clone()));
                lock(&keyboard).music_frame(&frame)
            });
            if let Err(error) = result {
                let _ = sender.send(MusicUpdate::Failed(error.to_string()));
            }
        });
        Ok(receiver)
    }

    /// Checks a firmware file without touching the keyboard; returns its size.
    pub fn firmware_check(&self, path: &Path) -> Outcome<usize> {
        let spec = self.with(|keyboard| Ok(keyboard.def.isp))?.ok_or("This model has no known flash layout")?;
        let image = isp::load_image(path, spec.firmware_size).map_err(|error| error.to_string())?;
        isp::check_image(&image, &spec).map_err(|error| error.to_string())?;
        Ok(image.len())
    }

    /// Firmware backup (`write == false`) or flash, on a worker thread.
    pub fn firmware_run(&self, path: PathBuf, write: bool, confirmation: &str) -> Outcome<Receiver<FirmwareUpdate>> {
        self.stop_music();
        let keyboard = self.keyboard()?;
        let (definition, demo) = {
            let guard = lock(&keyboard);
            (guard.def.clone(), guard.is_dry_run())
        };
        if demo {
            return Err("Firmware tools need a connected keyboard".into());
        }
        let spec = definition.isp.ok_or("This model has no known flash layout")?;
        let image = if write {
            if confirmation != format!("FLASH {}", definition.id) {
                return Err("Confirmation text does not match".into());
            }
            let image = isp::load_image(&path, spec.firmware_size).map_err(|error| error.to_string())?;
            isp::check_image(&image, &spec).map_err(|error| error.to_string())?;
            Some(image)
        } else {
            if path.exists() {
                return Err("The backup file already exists".into());
            }
            None
        };
        // Release the HID handle; the keyboard re-enumerates as the bootloader.
        *lock(&self.keyboard) = None;
        drop(keyboard);
        let (sender, receiver) = channel();
        std::thread::spawn(move || {
            let report = |step: &str, done, total| {
                let _ = sender.send(FirmwareUpdate::Progress { step: step.into(), done, total });
            };
            let result = (|| -> Result<(), tmkb_core::Error> {
                let mut api = hidapi::HidApi::new()?;
                if let Some(device_path) = tmkb_core::list_paths(&api, &definition).into_iter().next() {
                    isp::enter_isp(&api.open_path(&device_path)?)?;
                }
                let bootloader = isp::Isp::new(isp::find_isp(&mut api)?, spec);
                match &image {
                    None => {
                        let firmware = bootloader.read_firmware(&mut |done, total| report("read", done, total))?;
                        bootloader.reboot();
                        std::fs::write(&path, firmware)?;
                    }
                    Some(image) => {
                        bootloader.write_firmware(image, &mut |step, done, total| report(step, done, total))?;
                        bootloader.reboot();
                    }
                }
                Ok(())
            })();
            let _ = sender.send(FirmwareUpdate::Done(result.err().map(|error| error.to_string())));
        });
        Ok(receiver)
    }
}

/// `$XDG_DATA_HOME/<app id>`, or `~/.local/share/<app id>`.
fn data_dir_from(xdg_data_home: Option<String>, home: Option<String>) -> Option<PathBuf> {
    let base = xdg_data_home
        .filter(|value| Path::new(value).is_absolute())
        .map(PathBuf::from)
        .or_else(|| home.map(|home| Path::new(&home).join(".local/share")))?;
    Some(base.join(APP_ID))
}

fn data_file(name: &str) -> Outcome<PathBuf> {
    let dir = data_dir_from(std::env::var("XDG_DATA_HOME").ok(), std::env::var("HOME").ok())
        .ok_or("No home folder to keep app data in")?;
    std::fs::create_dir_all(&dir).map_err(|error| error.to_string())?;
    Ok(dir.join(name))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn data_dir_matches_the_tauri_build() {
        let from_xdg = data_dir_from(Some("/data".into()), Some("/home/k".into()));
        assert_eq!(from_xdg, Some(PathBuf::from("/data/io.github.khanh29204.tmkb")));
        let from_home = data_dir_from(None, Some("/home/k".into()));
        assert_eq!(from_home, Some(PathBuf::from("/home/k/.local/share/io.github.khanh29204.tmkb")));
        // A relative XDG value is invalid per the spec and is ignored.
        let relative = data_dir_from(Some("data".into()), Some("/home/k".into()));
        assert_eq!(relative, Some(PathBuf::from("/home/k/.local/share/io.github.khanh29204.tmkb")));
    }

    #[test]
    fn demo_session_round_trips_keys_and_light() {
        let session = Session::default();
        let status = session.connect();
        if !status.demo {
            return; // A real keyboard is plugged in; leave it alone.
        }
        let keymap = session.keymap().expect("keymap");
        assert!(!keymap.is_empty());
        let light = session.light().expect("light");
        session.set_light(&light).expect("set light");
        for key_lock in KeyLock::ALL {
            session.key_lock(key_lock).expect("lock");
        }
    }
}
