import { invoke } from "@tauri-apps/api/core";

export interface Rgb { r: number; g: number; b: number }
export interface KeyDef { index: number; hid: number; label: string; x: number; y: number; w: number }
export interface ModeDef { id: number; name: string; flags?: number }
export interface DeviceDef {
  id: string;
  name: string;
  layers: number;
  light: { default_mode: number; brightness_max: number; speed_max: number; modes: ModeDef[] };
  isp?: { firmware_size: number; bootloader_size: number; page_size: number } | null;
  keys: KeyDef[];
}
export interface Status { connected: boolean; demo: boolean; device: DeviceDef }
export interface LightState {
  mode: number; brightness: number; speed: number; colorful: boolean; color: Rgb; custom_profile: number | null;
}
export type MouseButton = "Left" | "Right" | "Middle" | "Back" | "Forward";
export type KeyAction =
  | { type: "none" }
  | { type: "key"; hid: number; mods: number }
  | { type: "mouse"; button: MouseButton }
  | { type: "consumer"; usage: number }
  | { type: "macro"; index: number; mode: number; count: number }
  | { type: "fn"; variant: number }
  | { type: "raw"; bytes: number[] };
export type MacroInput =
  | { kind: "key"; hid: number }
  | { kind: "mouse"; buttons: number }
  | { kind: "wheel"; up: boolean };
export interface MacroEvent { input: MacroInput; pressed: boolean; delay_ms: number }
export interface Macro { name: string; events: MacroEvent[] }
export interface Locks { win: boolean; alt_tab: boolean; alt_f4: boolean }

export const api = {
  connect: () => invoke<Status>("connect"),
  getLight: () => invoke<LightState>("get_light"),
  setLight: (a: { mode: number; brightness: number; speed: number; colorful: boolean; color: Rgb }) => invoke<void>("set_light", a),
  getLocks: () => invoke<Locks>("get_locks"),
  setLock: (name: keyof Locks, on: boolean) => invoke<void>("set_lock", { name, on }),
  getKeymap: () => invoke<KeyAction[]>("get_keymap"),
  setKeys: (changes: [number, KeyAction][]) => invoke<void>("set_keys", { changes }),
  resetKeys: () => invoke<void>("reset_keys"),
  getKeyColors: (profile: number) => invoke<Rgb[]>("get_key_colors", { profile }),
  setKeyColors: (profile: number, colors: Rgb[]) => invoke<void>("set_key_colors", { profile, colors }),
  loadMacros: () => invoke<Macro[]>("load_macros"),
  saveMacros: (macros: Macro[]) => invoke<void>("save_macros", { macros }),
  exportProfile: (path: string) => invoke<void>("export_profile", { path }),
  importProfile: (path: string) => invoke<void>("import_profile", { path }),
  musicStart: () => invoke<void>("music_start"),
  musicStop: () => invoke<void>("music_stop"),
  firmwareCheck: (path: string) => invoke<number>("firmware_check", { path }),
  firmwareRun: (path: string, write: boolean, confirm: string) => invoke<void>("firmware_run", { path, write, confirm }),
};

export const toHex = (c: Rgb) => "#" + [c.r, c.g, c.b].map((v) => v.toString(16).padStart(2, "0")).join("");
export const fromHex = (s: string): Rgb => ({
  r: parseInt(s.slice(1, 3), 16), g: parseInt(s.slice(3, 5), 16), b: parseInt(s.slice(5, 7), 16),
});
export const slot = (k: KeyDef) => k.index - 1;
