import { useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { M3eButton } from "@m3e/react/button";
import { M3eIcon } from "@m3e/react/icon";
import { api, toHex, type Rgb } from "../api";
import type { PageProps } from "../App";
import { Keyboard } from "../Keyboard";
import { t } from "../i18n";
import { run } from "../ui";
import { M3eSnackbar } from "@m3e/react/snackbar";

export function Music({ status }: PageProps) {
  const [on, setOn] = useState(false);
  const [frame, setFrame] = useState<Rgb[]>([]);

  useEffect(() => {
    const a = listen<Rgb[]>("music-frame", (e) => setFrame(e.payload));
    const b = listen<string>("music-error", (e) => (M3eSnackbar.open(e.payload, true), setOn(false)));
    return () => {
      a.then((f) => f());
      b.then((f) => f());
      api.musicStop();
    };
  }, []);

  const toggle = async () => {
    if (on) {
      await api.musicStop();
      setOn(false);
    } else if ((await run(api.musicStart())) !== undefined) {
      setOn(true);
    }
  };

  return (
    <div className="stack">
      <p className="hint">{t.musicHint}</p>
      <Keyboard keys={status.device.keys} fill={(s) => (frame[s] ? toHex(frame[s]) : undefined)} />
      <div className="actions">
        <M3eButton variant="filled" onClick={toggle}>
          <M3eIcon slot="icon" name={on ? "stop" : "play_arrow"} />
          {on ? t.stop : t.start}
        </M3eButton>
      </div>
    </div>
  );
}
