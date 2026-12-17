import { useEffect, useState } from "react";
import { M3eSelect } from "@m3e/react/select";
import { M3eOption } from "@m3e/react/option";
import { M3eFormField } from "@m3e/react/form-field";
import { M3eSlider, M3eSliderThumb } from "@m3e/react/slider";
import { M3eSwitch } from "@m3e/react/switch";
import { M3eButton } from "@m3e/react/button";
import { M3eCard } from "@m3e/react/card";
import { api, fromHex, toHex, type LightState } from "../api";
import type { PageProps } from "../App";
import { t } from "../i18n";
import { run } from "../ui";

export function Lighting({ status }: PageProps) {
  const L = status.device.light;
  const [s, setS] = useState<LightState>();
  useEffect(() => {
    run(api.getLight()).then((v) => v && setS(v));
  }, []);
  if (!s) return null;
  const set = (p: Partial<LightState>) => setS({ ...s, ...p });
  const apply = () =>
    run(api.setLight({ mode: s.mode, brightness: s.brightness, speed: s.speed, colorful: s.colorful, color: s.color }), t.saved);
  const off = s.mode === 0;

  return (
    <M3eCard variant="outlined" className="panel">
      <div slot="content" className="form">
        <M3eFormField>
          <label slot="label">{t.mode}</label>
          <M3eSelect value={String(s.mode)} onChange={(e) => set({ mode: Number((e.target as HTMLInputElement).value) })}>
            {L.modes.map((m) => (
              <M3eOption key={m.id} value={String(m.id)}>
                {m.name}
              </M3eOption>
            ))}
          </M3eSelect>
        </M3eFormField>
        <Slider label={t.brightness} max={L.brightness_max} value={s.brightness} disabled={off} onChange={(v) => set({ brightness: v })} />
        <Slider label={t.speed} max={L.speed_max} value={s.speed} disabled={off} onChange={(v) => set({ speed: v })} />
        <label className="row">
          <M3eSwitch checked={s.colorful} disabled={off} onChange={(e) => set({ colorful: (e.target as HTMLInputElement).checked })} />
          {t.colorful}
        </label>
        <label className="row">
          <input type="color" value={toHex(s.color)} disabled={off || s.colorful} onChange={(e) => set({ color: fromHex(e.target.value) })} />
          {t.color}
        </label>
        <div className="actions">
          <M3eButton variant="filled" onClick={apply}>
            {t.apply}
          </M3eButton>
        </div>
      </div>
    </M3eCard>
  );
}

export function Slider(p: { label: string; max: number; value: number; disabled?: boolean; onChange: (v: number) => void }) {
  return (
    <div className="slider">
      <span>{p.label}</span>
      <M3eSlider min={0} max={p.max} step={1} discrete labelled disabled={p.disabled}>
        <M3eSliderThumb value={p.value} onChange={(e) => p.onChange(Number((e.target as HTMLInputElement).value))} />
      </M3eSlider>
    </div>
  );
}
