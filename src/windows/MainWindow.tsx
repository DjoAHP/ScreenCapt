// Fenêtre principale de ScreenCapt : barre latérale + vue active.
import { useState } from "react";
import Sidebar, { type Tab } from "../components/Sidebar";
import HomeView from "../views/HomeView";
import LibraryView from "../views/LibraryView";
import PreferencesView from "../views/PreferencesView";

export default function MainWindow() {
  const [tab, setTab] = useState<Tab>("home");

  return (
    <div className="flex h-full bg-canvas text-ink">
      <Sidebar active={tab} onChange={setTab} />
      <main className="min-w-0 flex-1 overflow-y-auto p-6">
        {tab === "home" && <HomeView />}
        {tab === "library" && <LibraryView />}
        {tab === "preferences" && <PreferencesView />}
      </main>
    </div>
  );
}
