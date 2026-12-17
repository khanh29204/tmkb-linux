import { useEffect, useRef, useState } from "react";
import { M3eButton } from "@m3e/react/button";
import { M3eIconButton } from "@m3e/react/icon-button";
import { M3eIcon } from "@m3e/react/icon";
import { M3eList, M3eListItem } from "@m3e/react/list";
import { M3eLinearProgressIndicator } from "@m3e/react/progress-indicator";
import { api, type Macro, type MacroEvent } from "../api";
import type { PageProps } from "../App";
import { HID_KEYS, hidFromCode, hidName } from "../hid";
import { t } from "../i18n";
import { run } from "../ui";

const MAX_BYTES = 4096;
const MAX_MACROS = 100;
const MAX_DELAY = 0xfffff;
const size = (ms: Macro[]) => ms.reduce((n, m) => n + 4 + 1 + m.events.length * 4, 0);

function describe(e: MacroEvent) {
  const i = e.input;
  const what = i.kind === "key" ? hidName(i.hid) : i.kind === "mouse" ? `Mouse ${i.buttons}` : i.up ? "Wheel ↑" : "Wheel ↓";
  return `${what} ${e.pressed ? t.press : t.release}`;
}

export function Macros(_: PageProps) {
  const [list, setList] = useState<Macro[]>([]);
  const [cur, setCur] = useState(0);
  const [rec, setRec] = useState(false);
  const [addKey, setAddKey] = useState(4);
  const last = useRef(0);

  useEffect(() => {
    run(api.loadMacros()).then((m) => m && setList(m));
  }, []);

  const m = list[cur];
  const update = (f: (m: Macro) => Macro) => setList(list.map((x, i) => (i === cur ? f(x) : x)));
  const push = (ev: MacroEvent[]) =>
    update((x) => {
      const events = [...x.events];
      const now = performance.now();
      if (events.length && last.current) events[events.length - 1] = { ...events[events.length - 1], delay_ms: Math.min(MAX_DELAY, Math.round(now - last.current)) };
      last.current = now;
      return { ...x, events: [...events, ...ev] };
    });

  useEffect(() => {
    if (!rec) return;
    last.current = 0;
    const h = (e: KeyboardEvent) => {
      e.preventDefault();
      if (e.repeat) return;
      const hid = hidFromCode(e.code);
      if (hid !== undefined) push([{ input: { kind: "key", hid }, pressed: e.type === "keydown", delay_ms: 10 }]);
    };
    window.addEventListener("keydown", h, true);
    window.addEventListener("keyup", h, true);
    return () => {
      window.removeEventListener("keydown", h, true);
      window.removeEventListener("keyup", h, true);
    };
  });

  const bytes = size(list);
  return (
    <div className="split">
      <div className="side">
        <M3eList>
          {list.map((x, i) => (
            <M3eListItem key={i} className={i === cur ? "current" : ""} onClick={() => (setRec(false), setCur(i))}>
              M{i + 1} {x.name}
            </M3eListItem>
          ))}
        </M3eList>
        {!list.length && <p className="hint">{t.noMacro}</p>}
        <M3eButton
          variant="tonal"
          disabled={list.length >= MAX_MACROS}
          onClick={() => (setList([...list, { name: `${t.macros} ${list.length + 1}`, events: [] }]), setCur(list.length))}
        >
          <M3eIcon slot="icon" name="add" />
          {t.newMacro}
        </M3eButton>
        <M3eLinearProgressIndicator value={(bytes / MAX_BYTES) * 100} />
        <span className="hint">
          {bytes} / {MAX_BYTES} {t.bytes}
        </span>
      </div>
      {m && (
        <div className="stack grow">
          <div className="row">
            <input className="name" value={m.name} aria-label={t.name} onChange={(e) => update((x) => ({ ...x, name: e.target.value }))} />
            <M3eButton variant={rec ? "filled" : "tonal"} onClick={() => setRec(!rec)}>
              <M3eIcon slot="icon" name={rec ? "stop" : "fiber_manual_record"} />
              {rec ? t.stopRec : t.record}
            </M3eButton>
            <M3eIconButton aria-label={t.del} onClick={() => (setList(list.filter((_, i) => i !== cur)), setCur(0))}>
              <M3eIcon name="delete" />
            </M3eIconButton>
          </div>
          {rec && <p className="hint">{t.recordHint}</p>}
          <table className="events">
            <thead>
              <tr>
                <th>#</th>
                <th>{t.events}</th>
                <th>{t.delay}</th>
                <th />
              </tr>
            </thead>
            <tbody>
              {m.events.map((e, i) => (
                <tr key={i}>
                  <td>{i + 1}</td>
                  <td>{describe(e)}</td>
                  <td>
                    <input
                      type="number"
                      min={0}
                      max={MAX_DELAY}
                      value={e.delay_ms}
                      onChange={(ev) => {
                        const v = Math.min(MAX_DELAY, Math.max(0, ev.target.valueAsNumber || 0));
                        update((x) => ({ ...x, events: x.events.map((y, j) => (j === i ? { ...y, delay_ms: v } : y)) }));
                      }}
                    />
                  </td>
                  <td>
                    <M3eIconButton aria-label={t.del} onClick={() => update((x) => ({ ...x, events: x.events.filter((_, j) => j !== i) }))}>
                      <M3eIcon name="delete" />
                    </M3eIconButton>
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
          <div className="actions">
            <select value={addKey} onChange={(e) => setAddKey(Number(e.target.value))}>
              {HID_KEYS.map((k) => (
                <option key={k.hid} value={k.hid}>
                  {k.name}
                </option>
              ))}
            </select>
            <M3eButton variant="text" onClick={() => push(tap({ kind: "key", hid: addKey }))}>+ {t.actKey}</M3eButton>
            <M3eButton variant="text" onClick={() => push(tap({ kind: "mouse", buttons: 1 }))}>+ Click</M3eButton>
            <M3eButton variant="text" onClick={() => push([{ input: { kind: "wheel", up: true }, pressed: true, delay_ms: 10 }])}>+ Wheel ↑</M3eButton>
            <M3eButton variant="text" onClick={() => push([{ input: { kind: "wheel", up: false }, pressed: true, delay_ms: 10 }])}>+ Wheel ↓</M3eButton>
          </div>
        </div>
      )}
      <div className="footer">
        <M3eButton variant="filled" disabled={bytes > MAX_BYTES} onClick={() => run(api.saveMacros(list), t.saved)}>
          <M3eIcon slot="icon" name="save" />
          {t.write}
        </M3eButton>
      </div>
    </div>
  );
}

const tap = (input: MacroEvent["input"]): MacroEvent[] => [
  { input, pressed: true, delay_ms: 10 },
  { input, pressed: false, delay_ms: 10 },
];
