use std::io::{BufRead, Write};
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

use clap::{Parser, Subcommand};
use tmkb_core::device::{self, DeviceDef};
use tmkb_core::keymap::KeyAction;
use tmkb_core::lighting::{off, Rgb};
use tmkb_core::{isp, macros, Error, Keyboard};

#[derive(Parser)]
#[command(name = "tmkb", version, about = "Configure TMKB/Kemove keyboards on Linux")]
struct Cli {
    /// Device file (JSON) instead of auto-detecting a built-in model.
    #[arg(long, global = true)]
    device: Option<PathBuf>,
    /// Print the packets that would be sent; touch no hardware.
    #[arg(long, global = true)]
    dry_run: bool,
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// List supported models and which one is connected.
    List,
    /// Read everything the keyboard stores into a JSON file (read only).
    Backup { out: PathBuf },
    /// Show or change the light effect.
    Light {
        #[command(subcommand)]
        cmd: LightCmd,
    },
    /// Turn key locks on or off.
    Lock {
        #[arg(long)]
        win: Option<bool>,
        #[arg(long)]
        alt_tab: Option<bool>,
        #[arg(long)]
        alt_f4: Option<bool>,
    },
    /// Show or change what keys do (layer 0).
    Key {
        #[command(subcommand)]
        cmd: KeyCmd,
    },
    /// Per-key colors (custom light profiles 0-5).
    Color {
        #[command(subcommand)]
        cmd: ColorCmd,
    },
    /// Write macros from a JSON file (list of {name, events}).
    Macro { file: PathBuf },
    /// Music mode: light the keys from what the computer plays. Ctrl+C stops.
    Music,
    /// Firmware backup and flashing through the bootloader.
    Firmware {
        #[command(subcommand)]
        cmd: FwCmd,
    },
}

#[derive(Subcommand)]
enum LightCmd {
    Get,
    Set {
        /// Mode number (see `tmkb list`), 0 turns the light off.
        #[arg(long)]
        mode: u8,
        #[arg(long, default_value_t = 5)]
        brightness: u8,
        #[arg(long, default_value_t = 3)]
        speed: u8,
        /// One color like #ff8800. Without it the mode runs in rainbow colors.
        #[arg(long)]
        color: Option<String>,
    },
}

#[derive(Subcommand)]
enum KeyCmd {
    /// Show the current mapping.
    Get,
    /// Map a key (by label, e.g. CapsLock) to an action in JSON, e.g.
    /// '{"type":"key","hid":41,"mods":0}' or '{"type":"consumer","usage":233}'.
    Set { key: String, action: String },
    /// Put every key back to what it prints.
    Reset,
}

#[derive(Subcommand)]
enum ColorCmd {
    /// Show custom profile colors.
    Get {
        #[arg(long, default_value_t = 0)]
        profile: u8,
    },
    /// Color one key (or `all`) and show the profile.
    Set {
        key: String,
        color: String,
        #[arg(long, default_value_t = 0)]
        profile: u8,
    },
}

#[derive(Subcommand)]
enum FwCmd {
    /// Save the current firmware to a file (61440 bytes on the T63).
    Backup { out: PathBuf },
    /// Write a firmware image (.bin or .hex). Asks you to type a confirmation.
    Flash { file: PathBuf },
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    match run(cli) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e}");
            if matches!(e, Error::Hid(_)) {
                eprintln!("hint: install packaging/udev/70-tmkb.rules and replug the keyboard");
            }
            ExitCode::FAILURE
        }
    }
}

fn pick_def(cli: &Cli, api: Option<&hidapi::HidApi>) -> Result<DeviceDef, Error> {
    if let Some(p) = &cli.device {
        return device::load(p);
    }
    if let Some(d) = api.and_then(tmkb_core::detect) {
        return Ok(d);
    }
    if cli.dry_run {
        return Ok(device::find("tmkb-t63").unwrap());
    }
    Err(Error::NotFound("no supported keyboard connected".into()))
}

fn open(cli: &Cli) -> Result<Keyboard, Error> {
    if cli.dry_run {
        return Ok(Keyboard::dry_run(pick_def(cli, None)?));
    }
    let api = hidapi::HidApi::new()?;
    let def = pick_def(cli, Some(&api))?;
    Keyboard::open(&api, def)
}

fn key_slot(def: &DeviceDef, name: &str) -> Result<usize, Error> {
    let hits: Vec<_> = def.keys.iter().filter(|k| k.label.eq_ignore_ascii_case(name)).collect();
    match hits.as_slice() {
        [k] => Ok(k.slot()),
        [] => name.parse().map_err(|_| Error::Param("unknown key label (use the label or a slot number)")),
        _ => Err(Error::Param("label matches several keys; use a slot number")),
    }
}

fn color(s: &str) -> Result<Rgb, Error> {
    Rgb::parse(s).ok_or(Error::Param("color must look like #rrggbb"))
}

fn confirm(prompt: &str, expected: &str) -> bool {
    print!("{prompt}");
    std::io::stdout().flush().ok();
    let mut line = String::new();
    std::io::stdin().lock().read_line(&mut line).ok();
    line.trim() == expected
}

fn run(cli: Cli) -> Result<(), Error> {
    match &cli.cmd {
        Cmd::List => {
            let api = hidapi::HidApi::new().ok();
            for d in device::builtin() {
                let on = api.as_ref().is_some_and(|a| !tmkb_core::list_paths(a, &d).is_empty());
                println!("{} ({:04x}:{:04x}) {}", d.name, d.vendor_id, d.product_id, if on { "connected" } else { "" });
                for m in &d.light.modes {
                    println!("  mode {:>2}: {}", m.id, m.name);
                }
            }
            return Ok(());
        }
        Cmd::Firmware { cmd } => return firmware(&cli, cmd),
        _ => {}
    }

    let kb = open(&cli)?;
    match &cli.cmd {
        Cmd::Backup { out } => {
            let mut v = serde_json::json!({
                "device": kb.def.id,
                "config": hex(&kb.proto.get_config()?),
                "mode_colors": hex(&kb.proto.get_mode_colors()?),
                "layer0": hex(&kb.proto.get_matrix(0, 0)?),
            });
            for p in 0..=tmkb_core::lighting::MAX_CUSTOM_PROFILE {
                v[format!("key_colors_{p}")] = hex(&kb.proto.get_key_colors(p)?).into();
            }
            std::fs::write(out, serde_json::to_string_pretty(&v).unwrap())?;
            println!("saved {}", out.display());
        }
        Cmd::Light { cmd: LightCmd::Get } => {
            let l = kb.light()?;
            println!("{}", serde_json::to_string_pretty(&l).unwrap());
        }
        Cmd::Light { cmd: LightCmd::Set { mode, brightness, speed, color: c } } => {
            let rgb = c.as_deref().map(color).transpose()?;
            kb.set_light(*mode, *brightness, *speed, rgb.is_none(), rgb.unwrap_or(Rgb::BLACK))?;
        }
        Cmd::Lock { win, alt_tab, alt_f4 } => {
            for (o, v) in [(off::DISABLE_WIN, win), (off::DISABLE_ALT_TAB, alt_tab), (off::DISABLE_ALT_F4, alt_f4)] {
                if let Some(v) = v {
                    kb.set_flag(o, *v)?;
                }
            }
        }
        Cmd::Key { cmd: KeyCmd::Get } => {
            let l = kb.layer(0)?;
            for k in &kb.def.keys {
                println!("{:<10} {}", k.label, serde_json::to_string(&l.get(k.slot())).unwrap());
            }
        }
        Cmd::Key { cmd: KeyCmd::Set { key, action } } => {
            let slot = key_slot(&kb.def, key)?;
            let a: KeyAction = serde_json::from_str(action).map_err(|_| Error::Param("action is not valid JSON"))?;
            kb.remap(&[(slot, a)])?;
        }
        Cmd::Key { cmd: KeyCmd::Reset } => kb.set_layer(0, &kb.default_layer())?,
        Cmd::Color { cmd: ColorCmd::Get { profile } } => {
            let c = kb.key_colors(*profile)?;
            for k in &kb.def.keys {
                println!("{:<10} {}", k.label, c[k.slot()].hex());
            }
        }
        Cmd::Color { cmd: ColorCmd::Set { key, color: c, profile } } => {
            let rgb = color(c)?;
            let mut cols = kb.key_colors(*profile)?;
            if key == "all" {
                for k in &kb.def.keys {
                    cols[k.slot()] = rgb;
                }
            } else {
                cols[key_slot(&kb.def, key)?] = rgb;
            }
            kb.set_key_colors(*profile, &cols)?;
        }
        Cmd::Macro { file } => {
            let m: Vec<macros::Macro> =
                serde_json::from_slice(&std::fs::read(file)?).map_err(|e| Error::Device(e.to_string()))?;
            kb.set_macros(&m)?;
        }
        Cmd::Music => {
            let stop = Arc::new(AtomicBool::new(false));
            let mut sp = tmkb_core::music::Spectrum::new(&kb.def);
            let dry = kb.is_dry_run();
            let mut frames = 0;
            tmkb_core::music::capture(stop.clone(), |s| {
                let f = sp.frame(s);
                frames += 1;
                if dry && frames > 50 {
                    stop.store(true, std::sync::atomic::Ordering::Relaxed);
                }
                kb.music_frame(&f)
            })?;
        }
        Cmd::List | Cmd::Firmware { .. } => unreachable!(),
    }
    if kb.is_dry_run() {
        for p in kb.logged() {
            println!("SET {}", hex(&p[..8.max(p.iter().rposition(|&b| b != 0).unwrap_or(0) + 1)]));
        }
    }
    Ok(())
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn firmware(cli: &Cli, cmd: &FwCmd) -> Result<(), Error> {
    if cli.dry_run {
        return Err(Error::Param("firmware commands have no dry run"));
    }
    let mut api = hidapi::HidApi::new()?;
    let def = pick_def(cli, Some(&api))?;
    let spec = def.isp.ok_or(Error::Param("no flash layout for this model; firmware tools are off"))?;
    let image = match cmd {
        FwCmd::Backup { out } => {
            if out.exists() {
                return Err(Error::Param("output file exists; pick a new name"));
            }
            None
        }
        FwCmd::Flash { file } => {
            let img = isp::load_image(file, spec.firmware_size)?;
            isp::check_image(&img, &spec)?;
            println!("Image: {} ({} bytes)", file.display(), img.len());
            println!("Flashing the wrong firmware can leave {} unusable until it is", def.name);
            println!("reflashed. Keep your backup from `tmkb firmware backup` and do not");
            println!("unplug the keyboard while this runs.");
            if !confirm(&format!("Type FLASH {} to continue: ", def.id), &format!("FLASH {}", def.id)) {
                println!("cancelled");
                return Ok(());
            }
            Some(img)
        }
    };

    let path = tmkb_core::list_paths(&api, &def).into_iter().next();
    match path {
        Some(p) => {
            println!("Switching the keyboard to bootloader mode...");
            isp::enter_isp(&api.open_path(&p)?)?;
        }
        None => println!("Keyboard not found in normal mode, looking for the bootloader..."),
    }
    let dev = isp::find_isp(&mut api)?;
    let isp = isp::Isp::new(dev, spec);
    match (cmd, image) {
        (FwCmd::Backup { out }, _) => {
            let fw = isp.read_firmware(&mut |i, n| eprint!("\rreading {i}/{n}"))?;
            eprintln!();
            isp.reboot();
            std::fs::write(out, &fw)?;
            println!("saved {} ({} bytes)", out.display(), fw.len());
        }
        (FwCmd::Flash { .. }, Some(img)) => {
            isp.write_firmware(&img, &mut |step, i, n| eprint!("\r{step} {i}/{n}   "))?;
            eprintln!();
            isp.reboot();
            println!("done; the keyboard restarted");
        }
        _ => unreachable!(),
    }
    Ok(())
}
