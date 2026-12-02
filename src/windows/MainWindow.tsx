// Fenêtre principale de ScreenCapt : barre latérale + vue active.
import { useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import Sidebar, { type Tab } from "../components/Sidebar";
import HomeView from "../views/HomeView";
import PreferencesView from "../views/PreferencesView";
import { fireAndForget } from "../lib/async";

export default function MainWindow() {
  const [tab, setTab] = useState<Tab>("home");

  // Le menu de la barre système peut demander l'ouverture directe des
  // préférences (entrée « Préférences ») : on bascule alors l'onglet actif.
  useEffect(() => {
    const unlisten = listen("show-preferences", () => setTab("preferences"));
    return () => {
      fireAndForget(unlisten.then((off) => off()));
    };
  }, []);

  return (
    <div className="flex h-full bg-canvas text-ink">
      <Sidebar active={tab} onChange={setTab} />
      <main className="min-w-0 flex-1 overflow-y-auto p-6">
        {tab === "home" && <HomeView />}
        {tab === "preferences" && <PreferencesView />}
      </main>
    </div>
  );
}
