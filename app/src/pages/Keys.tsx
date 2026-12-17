import { useEffect, useMemo, useState } from "react";
import { M3eSegmentedButton, M3eButtonSegment } from "@m3e/react/segmented-button";
import { M3eButton } from "@m3e/react/button";
import { M3eSelect } from "@m3e/react/select";
import { M3eOption } from "@m3e/react/option";
import { M3eFormField } from "@m3e/react/form-field";
import { M3eCheckbox } from "@m3e/react/checkbox";
import { M3eIcon } from "@m3e/react/icon";
import { api, slot, type KeyAction, type Macro, type MouseButton } from "../api";
import type { PageProps } from "../App";
import { Keyboard } from "../Keyboard";
import { CONSUMER, HID_KEYS, MODS, actionLabel } from "../hid";
import { t } from "../i18n";
import { run } from "../ui";

type Kind = KeyAction["type"];
const KINDS: [Kind, string][] = [
  ["key", t.actKey], ["mouse", t.actMouse], ["consumer", t.actMedia], ["macro", t.actMacro], ["fn", t.actFn], ["none", t.actNone],
];
const BUTTONS: MouseButton[] = ["Left", "Right", "Middle", "Back", "Forward"];
const clamp = (n: number) => Math.min(255, Math.max(1, n || 1));
const val = (e: Event) => (e.target as HTMLInputElement).value;

export function Keys({ status }: PageProps) {
  const keys = status.device.keys;
  const [map, setMap] = useState<KeyAction[]>([]);
  const [changes, setChanges] = useState(new Map<number, KeyAction>());
  const [cur, setCur] = useState<number>();
  const [macros, setMacros] = useState<Macro[]>([]);

  const load = () => run(api.getKeymap()).then((m) => m && (setMap(m), setChanges(new Map())));
  useEffect(() => {
    load();
    run(api.loadMacros()).then((m) => m && setMacros(m));
  }, []);

  const eff = (s: number) => changes.get(s) ?? map[s];
  const a = cur === undefined ? undefined : eff(cur);
  const put = (v: KeyAction) => cur !== undefined && setChanges(new Map(changes).set(cur, v));
  const label = useMemo(() => (s: number) => actionLabel(eff(s)), [map, changes]);

  const setKind = (k: Kind) => {
    const d: Record<Kind, KeyAction> = {
      key: { type: "key", hid: 4, mods: 0 },
      mouse: { type: "mouse", button: "Left" },
      consumer: { type: "consumer", usage: CONSUMER[0][0] },
      macro: { type: "macro", index: 0, mode: 1, count: 1 },
      fn: { type: "fn", variant: 0 },
      none: { type: "none" },
      raw: { type: "none" },
    };
    if (a?.type !== k) put(d[k]);
  };

  return (
    <div className="stack">
      <Keyboard
        keys={keys}
        selected={cur === undefined ? undefined : new Set([cur])}
        onKey={(s) => setCur(s)}
        label={(k) => label(slot(k))}
        fill={(s) => (changes.has(s) ? "var(--md-sys-color-tertiary)" : undefined)}
      />
      {a === undefined ? (
        <p className="hint">{t.pickKey}</p>
      ) : (
        <div className="editor">
          <h2>
            {keys.find((k) => slot(k) === cur)?.label}
            <span className="hint"> · {actionLabel(a)}</span>
          </h2>
          <M3eSegmentedButton>
            {KINDS.map(([k, n]) => (
              <M3eButtonSegment key={k} checked={a.type === k} onClick={() => setKind(k)}>
                {n}
              </M3eButtonSegment>
            ))}
          </M3eSegmentedButton>
          {a.type === "key" && (
            <div className="row wrap">
              {MODS.map((m) => (
                <label key={m.bit} className="row">
                  <M3eCheckbox checked={!!(a.mods & m.bit)} onChange={() => put({ ...a, mods: a.mods ^ m.bit })} />
                  {m.name}
                </label>
              ))}
              <M3eFormField>
                <label slot="label">{t.actKey}</label>
                <M3eSelect value={String(a.hid)} onChange={(e) => put({ ...a, hid: Number(val(e)) })}>
                  <M3eOption value="0">—</M3eOption>
                  {HID_KEYS.map((k) => (
                    <M3eOption key={k.hid} value={String(k.hid)}>
                      {k.name}
                    </M3eOption>
                  ))}
                </M3eSelect>
              </M3eFormField>
            </div>
          )}
          {a.type === "mouse" && (
            <Pick value={a.button} options={BUTTONS.map((b) => [b, b])} onChange={(b) => put({ ...a, button: b as MouseButton })} />
          )}
          {a.type === "consumer" && (
            <Pick value={String(a.usage)} options={CONSUMER.map(([u, n]) => [String(u), n])} onChange={(u) => put({ ...a, usage: Number(u) })} />
          )}
          {a.type === "macro" && (
            <Pick
              value={String(a.index)}
              options={macros.map((m, i) => [String(i), `M${i + 1} ${m.name}`])}
              onChange={(i) => put({ ...a, index: Number(i) })}
            />
          )}
          {a.type === "macro" && (
            <label className="row">
              {t.playTimes}
              <input type="number" min={1} max={255} value={a.count} onChange={(e) => put({ ...a, count: clamp(e.target.valueAsNumber) })} />
            </label>
          )}
        </div>
      )}
      <div className="actions">
        <M3eButton variant="text" onClick={() => run(api.resetKeys(), t.saved).then(load)}>
          <M3eIcon slot="icon" name="restart_alt" />
          {t.resetKeys}
        </M3eButton>
        <span className="grow" />
        {changes.size > 0 && <span className="hint">{changes.size} {t.pending}</span>}
        <M3eButton
          variant="filled"
          disabled={!changes.size}
          onClick={() => run(api.setKeys([...changes.entries()]), t.saved).then(load)}
        >
          <M3eIcon slot="icon" name="save" />
          {t.write}
        </M3eButton>
      </div>
    </div>
  );
}

function Pick(p: { value: string; options: [string, string][]; onChange: (v: string) => void }) {
  return (
    <M3eFormField>
      <M3eSelect value={p.value} onChange={(e) => p.onChange(val(e))}>
        {p.options.map(([v, n]) => (
          <M3eOption key={v} value={v}>
            {n}
          </M3eOption>
        ))}
      </M3eSelect>
    </M3eFormField>
  );
}
