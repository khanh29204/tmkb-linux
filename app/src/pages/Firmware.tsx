import { useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { open, save } from "@tauri-apps/plugin-dialog";
import { M3eButton } from "@m3e/react/button";
import { M3eIcon } from "@m3e/react/icon";
import { M3eCard } from "@m3e/react/card";
import { M3eDialog } from "@m3e/react/dialog";
import { M3eLinearProgressIndicator } from "@m3e/react/progress-indicator";
import { M3eSnackbar } from "@m3e/react/snackbar";
import { api } from "../api";
import type { PageProps } from "../App";
import { t } from "../i18n";
import { run } from "../ui";

interface Progress { step: string; done: number; total: number }

export function Firmware({ status, onReconnect }: PageProps) {
  const dev = status.device;
  const [busy, setBusy] = useState<Progress>();
  const [file, setFile] = useState<{ path: string; size: number }>();
  const [typed, setTyped] = useState("");
  const phrase = `FLASH ${dev.id}`;

  useEffect(() => {
    const a = listen<Progress>("fw-progress", (e) => setBusy(e.payload));
    const b = listen<string | null>("fw-done", (e) => {
      setBusy(undefined);
      M3eSnackbar.open(e.payload ?? t.fwDone, true);
      onReconnect();
    });
    return () => {
      a.then((f) => f());
      b.then((f) => f());
    };
  }, []);

  if (status.demo || !dev.isp) return <p className="hint">{t.fwDemo}</p>;

  const backup = async () => {
    const path = await save({ defaultPath: `${dev.id}-backup.bin`, filters: [{ name: "Firmware", extensions: ["bin"] }] });
    if (!path) return;
    setBusy({ step: "start", done: 0, total: 1 });
    if ((await run(api.firmwareRun(path, false, ""))) === undefined) setBusy(undefined);
  };
  const choose = async () => {
    const path = await open({ filters: [{ name: "Firmware", extensions: ["bin", "hex"] }] });
    if (typeof path !== "string") return;
    const size = await run(api.firmwareCheck(path));
    if (size !== undefined) (setTyped(""), setFile({ path, size }));
  };
  const flash = async () => {
    const f = file!;
    setFile(undefined);
    setBusy({ step: "start", done: 0, total: 1 });
    if ((await run(api.firmwareRun(f.path, true, typed))) === undefined) setBusy(undefined);
  };

  return (
    <div className="stack">
      <M3eCard variant="outlined" className="warn">
        <div slot="content" className="row">
          <M3eIcon name="warning" />
          {t.fwWarn}
        </div>
      </M3eCard>
      <div className="actions">
        <M3eButton variant="tonal" disabled={!!busy} onClick={backup}>
          <M3eIcon slot="icon" name="download" />
          {t.fwBackup}
        </M3eButton>
        <M3eButton variant="outlined" disabled={!!busy} onClick={choose}>
          <M3eIcon slot="icon" name="upload" />
          {t.fwFlash}
        </M3eButton>
      </div>
      {busy && (
        <div className="stack">
          <span>{busy.step} {busy.done}/{busy.total}</span>
          <M3eLinearProgressIndicator value={(busy.done / Math.max(1, busy.total)) * 100} />
        </div>
      )}
      <M3eDialog open={!!file} onClosed={() => setFile(undefined)}>
        <span slot="header">{t.fwFlash}</span>
        <div className="stack">
          <span>
            {t.fwChecked}: {file?.path.split("/").pop()} ({file?.size} {t.bytes})
          </span>
          <span>
            {t.fwType} <code>{phrase}</code>
          </span>
          <input className="name" value={typed} onChange={(e) => setTyped(e.target.value)} />
        </div>
        <div slot="actions" className="actions">
          <M3eButton variant="text" onClick={() => setFile(undefined)}>
            {t.fwCancel}
          </M3eButton>
          <M3eButton variant="filled" disabled={typed !== phrase} onClick={flash}>
            {t.fwGo}
          </M3eButton>
        </div>
      </M3eDialog>
    </div>
  );
}
