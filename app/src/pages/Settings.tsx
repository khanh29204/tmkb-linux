import { useEffect, useState } from "react";
import { open, save } from "@tauri-apps/plugin-dialog";
import { M3eSwitch } from "@m3e/react/switch";
import { M3eButton } from "@m3e/react/button";
import { M3eIcon } from "@m3e/react/icon";
import { M3eCard } from "@m3e/react/card";
import { api, type Locks } from "../api";
import type { PageProps } from "../App";
import { t } from "../i18n";
import { run } from "../ui";

const ROWS: [keyof Locks, string][] = [["win", t.lockWin], ["alt_tab", t.lockAltTab], ["alt_f4", t.lockAltF4]];

export function Settings({ onReconnect }: PageProps) {
  const [locks, setLocks] = useState<Locks>();
  useEffect(() => {
    run(api.getLocks()).then((l) => l && setLocks(l));
  }, []);

  const toggle = async (k: keyof Locks, on: boolean) => {
    if ((await run(api.setLock(k, on), t.saved)) !== undefined && locks) setLocks({ ...locks, [k]: on });
  };
  const exp = async () => {
    const p = await save({ defaultPath: "tmkb-profile.json", filters: [{ name: "JSON", extensions: ["json"] }] });
    if (p) run(api.exportProfile(p), "OK");
  };
  const imp = async () => {
    const p = await open({ filters: [{ name: "JSON", extensions: ["json"] }] });
    if (typeof p === "string" && (await run(api.importProfile(p), t.saved)) !== undefined) onReconnect();
  };

  return (
    <div className="stack">
      <M3eCard variant="outlined" className="panel">
        <span slot="header">{t.locks}</span>
        <div slot="content" className="form">
          {locks &&
            ROWS.map(([k, n]) => (
              <label key={k} className="row">
                <M3eSwitch checked={locks[k]} onChange={(e) => toggle(k, (e.target as HTMLInputElement).checked)} />
                {n}
              </label>
            ))}
        </div>
      </M3eCard>
      <M3eCard variant="outlined" className="panel">
        <span slot="header">{t.profiles}</span>
        <div slot="content" className="form">
          <p className="hint">{t.profilesHint}</p>
          <div className="actions">
            <M3eButton variant="tonal" onClick={exp}>
              <M3eIcon slot="icon" name="download" />
              {t.exportP}
            </M3eButton>
            <M3eButton variant="tonal" onClick={imp}>
              <M3eIcon slot="icon" name="upload" />
              {t.importP}
            </M3eButton>
          </div>
        </div>
      </M3eCard>
    </div>
  );
}
