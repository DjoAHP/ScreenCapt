// Barre flottante des modes : accès rapide par raccourci global.
// Pill horizontale (verre sombre). Chaque bouton masque la barre **puis**
// déclenche un mode ; « Fermer » et « Échap » masquent la barre.
import { useCallback, useEffect, type ReactNode } from "react";
import {
  floatingBarRun,
  hideFloatingBar,
  type FloatingBarMode,
} from "../lib/tauri";
import { fireAndForget } from "../lib/async";

/** Icône « Écran » (un moniteur). */
function ScreenIcon() {
  return (
    <svg
      viewBox="0 0 20 20"
      aria-hidden
      className="h-4 w-4"
      fill="none"
      stroke="currentColor"
      strokeWidth={1.5}
      strokeLinecap="round"
      strokeLinejoin="round"
    >
      <rect x="2.5" y="3.5" width="15" height="10" rx="1.5" />
      <line x1="7" y1="16.5" x2="13" y2="16.5" />
    </svg>
  );
}

/** Icône « Fenêtre ». */
function WindowIcon() {
  return (
    <svg
      viewBox="0 0 20 20"
      aria-hidden
      className="h-4 w-4"
      fill="none"
      stroke="currentColor"
      strokeWidth={1.5}
      strokeLinecap="round"
      strokeLinejoin="round"
    >
      <rect x="3" y="4" width="14" height="12" rx="1.5" />
      <line x1="3" y1="8" x2="17" y2="8" />
    </svg>
  );
}

/** Icône « Zone » (recadrage). */
function ZoneIcon() {
  return (
    <svg
      viewBox="0 0 20 20"
      aria-hidden
      className="h-4 w-4"
      fill="none"
      stroke="currentColor"
      strokeWidth={1.5}
      strokeLinecap="round"
      strokeLinejoin="round"
    >
      <path d="M7 2.5v10.5h10.5" />
      <path d="M2.5 7h10.5v10.5" />
    </svg>
  );
}

/** Icône « Fermer ». */
function CloseIcon() {
  return (
    <svg
      viewBox="0 0 20 20"
      aria-hidden
      className="h-4 w-4"
      fill="none"
      stroke="currentColor"
      strokeWidth={1.5}
      strokeLinecap="round"
      strokeLinejoin="round"
    >
      <line x1="6" y1="6" x2="14" y2="14" />
      <line x1="14" y1="6" x2="6" y2="14" />
    </svg>
  );
}

/** Une entrée de la barre. */
const MODES: { mode: FloatingBarMode; label: string; icon: ReactNode }[] = [
  { mode: "screen", label: "Écran", icon: <ScreenIcon /> },
  { mode: "window", label: "Fenêtre", icon: <WindowIcon /> },
  { mode: "region", label: "Zone", icon: <ZoneIcon /> },
];

const modeButtonClass =
  "flex flex-col items-center gap-0.5 whitespace-nowrap rounded-full px-2.5 py-1 text-[11px] leading-none text-muted transition hover:bg-white/10 hover:text-ink active:scale-[0.97]";

function FloatingBarWindow() {
  const run = useCallback((mode: FloatingBarMode) => {
    // Le backend masque la barre avant de lancer le flux : « fire and forget ».
    fireAndForget(floatingBarRun(mode));
  }, []);

  const close = useCallback(() => {
    fireAndForget(hideFloatingBar());
  }, []);

  // `Échap` ferme la barre.
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") close();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [close]);

  // La fenêtre Tauri est **plus grande que la pilule** : elle réserve une marge
  // transparente pour que l'ombre portée (`glass-pill`, blur 40 px) ne soit pas
  // rognée par les bords de la fenêtre. La pilule est donc épinglée en haut
  // (`pt-6` = 24 px) et centrée horizontalement ; le backend remonte la fenêtre
  // de ces 24 px pour que la pilule garde la même position à l'écran
  // (cf. `floating.rs`, `TOP_PAD` / `BAR_MARGIN`).
  return (
    <div className="flex h-full w-full items-start justify-center bg-transparent pt-6">
      <div className="glass-pill flex items-center gap-1 px-1.5 py-1">
        {MODES.map((m) => (
          <button
            key={m.mode}
            type="button"
            title={m.label}
            onClick={() => run(m.mode)}
            className={modeButtonClass}
          >
            {m.icon}
            <span>{m.label}</span>
          </button>
        ))}

        <span className="mx-0.5 h-7 w-px bg-white/15" aria-hidden />

        <button
          type="button"
          title="Fermer (Échap)"
          aria-label="Fermer la barre flottante"
          onClick={close}
          className="rounded-full px-2 py-1.5 text-muted transition hover:bg-white/10 hover:text-ink active:scale-[0.97]"
        >
          <CloseIcon />
        </button>
      </div>
    </div>
  );
}

export default FloatingBarWindow;
