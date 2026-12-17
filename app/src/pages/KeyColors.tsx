import { useEffect, useState } from "react";
import { M3eSegmentedButton, M3eButtonSegment } from "@m3e/react/segmented-button";
import { M3eButton } from "@m3e/react/button";
import { M3eIcon } from "@m3e/react/icon";
import { api, fromHex, slot, toHex, type Rgb } from "../api";
import type { PageProps } from "../App";
import { Keyboard } from "../Keyboard";
import { t } from "../i18n";
import { run } from "../ui";

const PROFILES = [0, 1, 2, 3, 4, 5];

export function KeyColors({ status }: PageProps) {
  const keys = status.device.keys;
  const [profile, setProfile] = useState(0);
  const [colors, setColors] = useState<Rgb[]>([]);
  const [sel, setSel] = useState(new Set<number>());
  const [pick, setPick] = useState("#ff6a00");

  useEffect(() => {
    run(api.getKeyColors(profile)).then((c) => c && setColors(c));
  }, [profile]);

  const paint = (slots: number[]) => {
    const c = [...colors];
    for (const s of slots) c[s] = fromHex(pick);
    setColors(c);
  };
  const onKey = (s: number, e: React.MouseEvent) => {
    const n = new Set(e.ctrlKey || e.shiftKey ? sel : []);
    n.has(s) ? n.delete(s) : n.add(s);
    setSel(n);
  };

  return (
    <div className="stack">
      <M3eSegmentedButton>
        {PROFILES.map((p) => (
          <M3eButtonSegment key={p} checked={p === profile} onClick={() => setProfile(p)}>
            {t.profile} {p + 1}
          </M3eButtonSegment>
        ))}
      </M3eSegmentedButton>
      <Keyboard keys={keys} selected={sel} onKey={onKey} fill={(s) => colors[s] && toHex(colors[s])} />
      <p className="hint">{t.selectHint}</p>
      <div className="actions">
        <input type="color" value={pick} onChange={(e) => setPick(e.target.value)} />
        <M3eButton variant="tonal" disabled={!sel.size} onClick={() => paint([...sel])}>
          {t.fillSelected}
        </M3eButton>
        <M3eButton variant="tonal" onClick={() => paint(keys.map(slot))}>
          {t.fillAll}
        </M3eButton>
        <M3eButton variant="text" onClick={() => setSel(new Set())}>
          {t.clearSel}
        </M3eButton>
        <span className="grow" />
        <M3eButton variant="filled" disabled={!colors.length} onClick={() => run(api.setKeyColors(profile, colors), t.saved)}>
          <M3eIcon slot="icon" name="save" />
          {t.write}
        </M3eButton>
      </div>
    </div>
  );
}
