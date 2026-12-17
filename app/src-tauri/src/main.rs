#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::{Arc, Mutex, MutexGuard};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager, State};
use tmkb_core::device::{self, DeviceDef};
use tmkb_core::keymap::KeyAction;
use tmkb_core::lighting::{off, LightState, Rgb};
use tmkb_core::macros::Macro;
use tmkb_core::{isp, Keyboard};

type Res<T> = Result<T, String>;

#[derive(Default)]
struct App {
    kb: Mutex<Option<Arc<Mutex<Keyboard>>>>,
    music: Mutex<Option<Arc<AtomicBool>>>,
}

/// Locks even after a panic in another command, so one bug can't leave every
/// later command stuck on a poisoned lock.
fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

impl App {
    fn kb(&self) -> Res<Arc<Mutex<Keyboard>>> {
        lock(&self.kb).clone().ok_or_else(|| "Keyboard not connected".into())
    }
    /// Runs `f` on the keyboard. A panic comes back as an error message, so
    /// the page shows it instead of waiting forever for an answer.
    fn with<T>(&self, f: impl FnOnce(&Keyboard) -> Result<T, tmkb_core::Error>) -> Res<T> {
        let kb = self.kb()?;
        let g = lock(&kb);
        match catch_unwind(AssertUnwindSafe(|| f(&g))) {
            Ok(r) => r.map_err(|e| e.to_string()),
            Err(p) => Err(format!(
                "Internal error: {}",
                p.downcast_ref::<&str>().copied().or(p.downcast_ref::<String>().map(String::as_str)).unwrap_or("panic")
            )),
        }
    }
}

#[derive(Serialize)]
struct Status {
    connected: bool,
    demo: bool,
    device: DeviceDef,
}

/// Opens the first supported keyboard. With none plugged in, the app runs in
/// demo mode: every change is logged and nothing reaches hardware.
#[tauri::command]
fn connect(app: State<App>) -> Res<Status> {
    stop_music(&app);
    let found = hidapi::HidApi::new().ok().and_then(|api| {
        let def = tmkb_core::detect(&api)?;
        Keyboard::open(&api, def).ok()
    });
    let kb = found.unwrap_or_else(|| Keyboard::dry_run(device::find("tmkb-t63").expect("built-in device")));
    let st = Status { connected: true, demo: kb.is_dry_run(), device: kb.def.clone() };
    *lock(&app.kb) = Some(Arc::new(Mutex::new(kb)));
    Ok(st)
}

#[tauri::command]
fn get_light(app: State<App>) -> Res<LightState> {
    app.with(|k| k.light())
}

#[tauri::command]
fn set_light(app: State<App>, mode: u8, brightness: u8, speed: u8, colorful: bool, color: Rgb) -> Res<()> {
    app.with(|k| k.set_light(mode, brightness, speed, colorful, color))
}

#[derive(Serialize, Deserialize)]
struct Locks {
    win: bool,
    alt_tab: bool,
    alt_f4: bool,
}

#[tauri::command]
fn get_locks(app: State<App>) -> Res<Locks> {
    app.with(|k| {
        let c = k.config()?;
        Ok(Locks { win: c.flag(off::DISABLE_WIN), alt_tab: c.flag(off::DISABLE_ALT_TAB), alt_f4: c.flag(off::DISABLE_ALT_F4) })
    })
}

#[tauri::command]
fn set_lock(app: State<App>, name: String, on: bool) -> Res<()> {
    let o = match name.as_str() {
        "win" => off::DISABLE_WIN,
        "alt_tab" => off::DISABLE_ALT_TAB,
        "alt_f4" => off::DISABLE_ALT_F4,
        _ => return Err("unknown lock".into()),
    };
    app.with(|k| k.set_flag(o, on))
}

/// Layer 0 actions, indexed by matrix slot.
#[tauri::command]
fn get_keymap(app: State<App>) -> Res<Vec<KeyAction>> {
    app.with(|k| {
        let l = k.layer(0)?;
        Ok((0..l.0.len()).map(|i| l.get(i)).collect())
    })
}

#[tauri::command]
fn set_keys(app: State<App>, changes: Vec<(usize, KeyAction)>) -> Res<()> {
    app.with(|k| k.remap(&changes))
}

#[tauri::command]
fn reset_keys(app: State<App>) -> Res<()> {
    app.with(|k| k.set_layer(0, &k.default_layer()))
}

#[tauri::command]
fn get_key_colors(app: State<App>, profile: u8) -> Res<Vec<Rgb>> {
    app.with(|k| k.key_colors(profile))
}

#[tauri::command]
fn set_key_colors(app: State<App>, profile: u8, colors: Vec<Rgb>) -> Res<()> {
    app.with(|k| k.set_key_colors(profile, &colors))
}

fn data_file(h: &AppHandle, name: &str) -> Res<PathBuf> {
    let dir = h.path().app_data_dir().map_err(|e| e.to_string())?;
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    Ok(dir.join(name))
}

/// The keyboard keeps no macro names, so the list lives on disk too.
#[tauri::command]
fn load_macros(h: AppHandle) -> Res<Vec<Macro>> {
    match std::fs::read(data_file(&h, "macros.json")?) {
        Ok(b) => serde_json::from_slice(&b).map_err(|e| e.to_string()),
        Err(_) => Ok(Vec::new()),
    }
}

#[tauri::command]
fn save_macros(h: AppHandle, app: State<App>, macros: Vec<Macro>) -> Res<()> {
    app.with(|k| k.set_macros(&macros))?;
    std::fs::write(data_file(&h, "macros.json")?, serde_json::to_vec_pretty(&macros).unwrap()).map_err(|e| e.to_string())
}

/// A profile as the Windows app keeps it: on the computer, applied on demand.
#[derive(Serialize, Deserialize)]
struct Profile {
    light: LightState,
    keymap: Vec<KeyAction>,
    key_colors: Vec<Rgb>,
}

#[tauri::command]
fn export_profile(app: State<App>, path: PathBuf) -> Res<()> {
    let p = app.with(|k| {
        let light = k.light()?;
        let l = k.layer(0)?;
        Ok(Profile {
            key_colors: k.key_colors(light.custom_profile.unwrap_or(0))?,
            keymap: (0..l.0.len()).map(|i| l.get(i)).collect(),
            light,
        })
    })?;
    std::fs::write(path, serde_json::to_vec_pretty(&p).unwrap()).map_err(|e| e.to_string())
}

#[tauri::command]
fn import_profile(app: State<App>, path: PathBuf) -> Res<()> {
    let p: Profile = serde_json::from_slice(&std::fs::read(path).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    app.with(|k| {
        let changes: Vec<_> = p.keymap.into_iter().enumerate().collect();
        k.remap(&changes)?;
        if let Some(cp) = p.light.custom_profile {
            k.set_key_colors(cp, &p.key_colors)?;
        }
        let l = p.light;
        k.set_light(l.mode, l.brightness, l.speed, l.colorful, l.color)
    })
}

fn stop_music(app: &App) {
    if let Some(s) = lock(&app.music).take() {
        s.store(true, Ordering::Relaxed);
    }
}

#[tauri::command]
fn music_start(h: AppHandle, app: State<App>) -> Res<()> {
    stop_music(&app);
    let kb = app.kb()?;
    let stop = Arc::new(AtomicBool::new(false));
    *lock(&app.music) = Some(stop.clone());
    std::thread::spawn(move || {
        let mut sp = tmkb_core::music::Spectrum::new(&lock(&kb).def);
        let r = tmkb_core::music::capture(stop, |s| {
            let f = sp.frame(s);
            let _ = h.emit("music-frame", &f);
            lock(&kb).music_frame(&f)
        });
        if let Err(e) = r {
            let _ = h.emit("music-error", e.to_string());
        }
    });
    Ok(())
}

#[tauri::command]
fn music_stop(app: State<App>) {
    stop_music(&app);
}

#[derive(Clone, Serialize)]
struct Progress {
    step: String,
    done: usize,
    total: usize,
}

/// Checks a firmware file without touching the keyboard.
#[tauri::command]
fn firmware_check(app: State<App>, path: PathBuf) -> Res<usize> {
    let spec = app.with(|k| Ok(k.def.isp))?.ok_or("This model has no known flash layout")?;
    let img = isp::load_image(&path, spec.firmware_size).map_err(|e| e.to_string())?;
    isp::check_image(&img, &spec).map_err(|e| e.to_string())?;
    Ok(img.len())
}

/// Firmware backup (`write == None`) or flash. Runs on a worker thread and
/// reports through `fw-progress`, then `fw-done` with an error string or null.
#[tauri::command]
fn firmware_run(h: AppHandle, app: State<App>, path: PathBuf, write: bool, confirm: String) -> Res<()> {
    stop_music(&app);
    let kb = app.kb()?;
    let (def, demo) = {
        let k = lock(&kb);
        (k.def.clone(), k.is_dry_run())
    };
    if demo {
        return Err("Firmware tools need a connected keyboard".into());
    }
    let spec = def.isp.ok_or("This model has no known flash layout")?;
    let image = if write {
        if confirm != format!("FLASH {}", def.id) {
            return Err("Confirmation text does not match".into());
        }
        let img = isp::load_image(&path, spec.firmware_size).map_err(|e| e.to_string())?;
        isp::check_image(&img, &spec).map_err(|e| e.to_string())?;
        Some(img)
    } else {
        if path.exists() {
            return Err("The backup file already exists".into());
        }
        None
    };
    // Release the HID handle; the keyboard re-enumerates as the bootloader.
    *lock(&app.kb) = None;
    drop(kb);
    std::thread::spawn(move || {
        let emit = |step: &str, done, total| {
            let _ = h.emit("fw-progress", Progress { step: step.into(), done, total });
        };
        let r = (|| -> Result<(), tmkb_core::Error> {
            let mut api = hidapi::HidApi::new()?;
            if let Some(p) = tmkb_core::list_paths(&api, &def).into_iter().next() {
                isp::enter_isp(&api.open_path(&p)?)?;
            }
            let isp = isp::Isp::new(isp::find_isp(&mut api)?, spec);
            match &image {
                None => {
                    let fw = isp.read_firmware(&mut |i, n| emit("read", i, n))?;
                    isp.reboot();
                    std::fs::write(&path, fw)?;
                }
                Some(img) => {
                    isp.write_firmware(img, &mut |s, i, n| emit(s, i, n))?;
                    isp.reboot();
                }
            }
            Ok(())
        })();
        let _ = h.emit("fw-done", r.err().map(|e| e.to_string()));
    });
    Ok(())
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(App::default())
        .invoke_handler(tauri::generate_handler![
            connect,
            get_light,
            set_light,
            get_locks,
            set_lock,
            get_keymap,
            set_keys,
            reset_keys,
            get_key_colors,
            set_key_colors,
            load_macros,
            save_macros,
            export_profile,
            import_profile,
            music_start,
            music_stop,
            firmware_check,
            firmware_run,
        ])
        .run(tauri::generate_context!())
        .expect("failed to start");
}
