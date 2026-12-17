// HID keyboard usages (page 7) with short names, and browser KeyboardEvent.code
// to usage, used to pick remap targets and to record macros.
import type { KeyAction } from "./api";

const names: Record<number, string> = {};
const codes: Record<string, number> = {};
const add = (hid: number, name: string, code?: string) => {
  names[hid] = name;
  if (code) codes[code] = hid;
};
for (let i = 0; i < 26; i++) {
  const c = String.fromCharCode(65 + i);
  add(4 + i, c, "Key" + c);
}
for (let i = 1; i <= 9; i++) add(29 + i, String(i), "Digit" + i);
add(39, "0", "Digit0");
(
  [
    [40, "Enter", "Enter"], [41, "Esc", "Escape"], [42, "Backspace", "Backspace"], [43, "Tab", "Tab"],
    [44, "Space", "Space"], [45, "-", "Minus"], [46, "=", "Equal"], [47, "[", "BracketLeft"],
    [48, "]", "BracketRight"], [49, "\\", "Backslash"], [51, ";", "Semicolon"], [52, "'", "Quote"],
    [53, "`", "Backquote"], [54, ",", "Comma"], [55, ".", "Period"], [56, "/", "Slash"],
    [57, "CapsLock", "CapsLock"], [70, "PrtSc", "PrintScreen"], [71, "ScrLk", "ScrollLock"],
    [72, "Pause", "Pause"], [73, "Insert", "Insert"], [74, "Home", "Home"], [75, "PgUp", "PageUp"],
    [76, "Delete", "Delete"], [77, "End", "End"], [78, "PgDn", "PageDown"], [79, "→", "ArrowRight"],
    [80, "←", "ArrowLeft"], [81, "↓", "ArrowDown"], [82, "↑", "ArrowUp"], [83, "NumLock", "NumLock"],
    [84, "Num /", "NumpadDivide"], [85, "Num *", "NumpadMultiply"], [86, "Num -", "NumpadSubtract"],
    [87, "Num +", "NumpadAdd"], [88, "Num Enter", "NumpadEnter"], [99, "Num .", "NumpadDecimal"],
    [101, "Menu", "ContextMenu"],
    [0xe0, "LCtrl", "ControlLeft"], [0xe1, "LShift", "ShiftLeft"], [0xe2, "LAlt", "AltLeft"],
    [0xe3, "LWin", "MetaLeft"], [0xe4, "RCtrl", "ControlRight"], [0xe5, "RShift", "ShiftRight"],
    [0xe6, "RAlt", "AltRight"], [0xe7, "RWin", "MetaRight"],
  ] as [number, string, string][]
).forEach(([h, n, c]) => add(h, n, c));
for (let i = 1; i <= 9; i++) add(88 + i, "Num " + i, "Numpad" + i);
add(98, "Num 0", "Numpad0");
for (let i = 1; i <= 12; i++) add(57 + i, "F" + i, "F" + i);
for (let i = 13; i <= 24; i++) add(91 + i, "F" + i, "F" + i);

export const hidName = (h: number) => names[h] ?? `0x${h.toString(16)}`;
export const hidFromCode = (code: string): number | undefined => codes[code];
export const HID_KEYS = Object.entries(names)
  .map(([h, n]) => ({ hid: Number(h), name: n }))
  .filter((k) => k.hid < 0xe0);

/** Modifier bits as the keyboard stores them. */
export const MODS = [
  { bit: 0x01, name: "LCtrl" }, { bit: 0x02, name: "LShift" }, { bit: 0x04, name: "LAlt" }, { bit: 0x08, name: "LWin" },
  { bit: 0x10, name: "RCtrl" }, { bit: 0x20, name: "RShift" }, { bit: 0x40, name: "RAlt" }, { bit: 0x80, name: "RWin" },
];

/** Consumer usages the Windows app offers (same list as tmkb-core). */
export const CONSUMER = [
  [0x183, "Media player"], [0xcd, "Play/Pause"], [0xb7, "Stop"], [0xb6, "Previous track"], [0xb5, "Next track"],
  [0xe9, "Volume up"], [0xea, "Volume down"], [0xe2, "Mute"], [0x18a, "Mail"], [0x192, "Calculator"],
  [0x194, "My computer"], [0x221, "Web search"], [0x223, "Web home"], [0x224, "Web back"],
  [0x225, "Web forward"], [0x226, "Web stop"], [0x227, "Web refresh"], [0x22a, "Web favorites"],
] as [number, string][];

export function actionLabel(a: KeyAction | undefined): string {
  if (!a) return "";
  switch (a.type) {
    case "none": return "—";
    case "key": {
      const m = MODS.filter((x) => a.mods & x.bit).map((x) => x.name.slice(1));
      if (a.hid) m.push(hidName(a.hid));
      return m.join("+") || "—";
    }
    case "mouse": return "Mouse " + a.button;
    case "consumer": return CONSUMER.find(([u]) => u === a.usage)?.[1] ?? "Media";
    case "macro": return "M" + (a.index + 1);
    case "fn": return a.variant ? "Fn2" : "Fn";
    case "raw": return "?";
  }
}
