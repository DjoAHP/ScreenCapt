// Barre latérale : navigation entre les espaces de la fenêtre principale.
import type { ReactNode } from "react";

/** Onglets disponibles dans la fenêtre principale. */
export type Tab = "home" | "library" | "preferences";

interface SidebarProps {
  active: Tab;
  onChange: (tab: Tab) => void;
}

/** Un élément de navigation : libellé + icône SVG en trait. */
const ITEMS: { id: Tab; label: string; icon: ReactNode }[] = [
  {
    id: "home",
    label: "Accueil",
    icon: (
      <svg viewBox="0 0 24 24" className="h-4 w-4" fill="none" stroke="currentColor" strokeWidth={1.6}>
        <path d="M3 11l9-8 9 8" />
        <path d="M5 10v10h14V10" />
      </svg>
    ),
  },
  {
    id: "library",
    label: "Bibliothèque",
    icon: (
      <svg viewBox="0 0 24 24" className="h-4 w-4" fill="none" stroke="currentColor" strokeWidth={1.6}>
        <rect x="3" y="4" width="18" height="16" rx="2" />
        <path d="M3 9h18" />
      </svg>
    ),
  },
  {
    id: "preferences",
    label: "Préférences",
    icon: (
      <svg viewBox="0 0 24 24" className="h-4 w-4" fill="none" stroke="currentColor" strokeWidth={1.6}>
        <circle cx="12" cy="12" r="3" />
        <path d="M12 3v3M12 18v3M3 12h3M18 12h3" />
      </svg>
    ),
  },
];

export default function Sidebar({ active, onChange }: SidebarProps) {
  return (
    <aside className="flex w-[210px] shrink-0 flex-col gap-1.5 border-r border-white/10 bg-white/[0.03] px-3 py-4">
      <div className="flex items-center gap-2 px-2 pb-3 text-sm font-bold">
        <img src="/logo.svg" alt="" className="h-5 w-5" />
        Screen<span className="text-accent">Capt</span>
      </div>

      {ITEMS.map((item) => {
        const isActive = item.id === active;
        return (
          <button
            key={item.id}
            type="button"
            onClick={() => onChange(item.id)}
            className={`flex items-center gap-2.5 rounded-[10px] px-3 py-2 text-left text-[12.5px] transition ${
              isActive
                ? "border border-accent/30 bg-accent/15 text-white"
                : "border border-transparent text-muted hover:bg-white/5 hover:text-ink"
            }`}
          >
            {item.icon}
            {item.label}
          </button>
        );
      })}

      <span className="mt-auto px-2 text-[10px] text-muted/60">v0.1 · SP1</span>
    </aside>
  );
}
