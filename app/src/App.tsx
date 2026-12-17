import { useEffect, useState } from "react";
import { M3eTheme } from "@m3e/react/theme";
import { M3eNavRail } from "@m3e/react/nav-rail";
import { M3eNavItem } from "@m3e/react/nav-bar";
import { M3eIcon } from "@m3e/react/icon";
import { M3eButton } from "@m3e/react/button";
import { api, type Status } from "./api";
import { t } from "./i18n";
import { run } from "./ui";
import { Lighting } from "./pages/Lighting";
import { KeyColors } from "./pages/KeyColors";
import { Keys } from "./pages/Keys";
import { Macros } from "./pages/Macros";
import { Music } from "./pages/Music";
import { Firmware } from "./pages/Firmware";
import { Settings } from "./pages/Settings";

const PAGES = [
  { id: "light", icon: "lightbulb", label: t.lighting, El: Lighting },
  { id: "colors", icon: "palette", label: t.keyColors, El: KeyColors },
  { id: "keys", icon: "keyboard", label: t.keys, El: Keys },
  { id: "macros", icon: "smart_toy", label: t.macros, El: Macros },
  { id: "music", icon: "music_note", label: t.music, El: Music },
  { id: "fw", icon: "memory", label: t.firmware, El: Firmware },
  { id: "settings", icon: "settings", label: t.settings, El: Settings },
];

export function App() {
  const [status, setStatus] = useState<Status>();
  const [page, setPage] = useState("light");
  const [gen, setGen] = useState(0);

  const connect = async () => {
    const s = await run(api.connect());
    if (s) {
      setStatus(s);
      setGen((g) => g + 1);
    }
  };
  useEffect(() => {
    connect();
  }, []);

  const Page = PAGES.find((p) => p.id === page)!.El;
  return (
    <M3eTheme color="#4a5c92" scheme="auto" motion="expressive">
      <div className="shell">
        <M3eNavRail mode="expanded" className="rail">
          {PAGES.map((p) => (
            <M3eNavItem key={p.id} selected={page === p.id} onClick={() => setPage(p.id)}>
              <M3eIcon slot="icon" name={p.icon} />
              {p.label}
            </M3eNavItem>
          ))}
        </M3eNavRail>
        <main>
          <header>
            <h1>{status?.device.name ?? "TMKB"}</h1>
            <M3eButton variant="tonal" onClick={connect}>
              <M3eIcon slot="icon" name="refresh" />
              {t.reconnect}
            </M3eButton>
          </header>
          {status?.demo && <div className="banner">{t.demo}</div>}
          {status && <Page key={page + gen} status={status} onReconnect={connect} />}
        </main>
      </div>
    </M3eTheme>
  );
}

export interface PageProps {
  status: Status;
  onReconnect: () => void;
}
