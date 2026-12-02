// Sélecteur de fenêtre (jalon F) : overlay transparent plein moniteur.
//
// Le backend résout la fenêtre sous le curseur et renvoie son rectangle en
// pixels LOGIQUES locaux (déjà convertis) ; on l'interroge à intervalle court.
// Un `box-shadow` énorme assombrit tout SAUF le rectangle ciblé.
import { useEffect, useState } from "react";
import {
  cancelPick,
  confirmWindowPick,
  windowTarget,
  type WindowInfo,
} from "../lib/tauri";
import { fireAndForget } from "../lib/async";

/** Fréquence d'interrogation (ms) : ~22 Hz, fluide et peu coûteux. */
const POLL_MS = 45;

export default function WindowPicker() {
  const [target, setTarget] = useState<WindowInfo | null>(null);

  // Suit la fenêtre sous le curseur.
  useEffect(() => {
    let alive = true;
    const tick = () => {
      windowTarget()
        .then((t) => {
          if (alive) setTarget(t);
        })
        .catch(() => {
          /* pas de fenêtre sélectionnable : on ne fait rien */
        });
    };
    tick();
    const id = window.setInterval(tick, POLL_MS);
    return () => {
      alive = false;
      window.clearInterval(id);
    };
  }, []);

  // `Échap` annule.
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") fireAndForget(cancelPick());
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

  return (
    <div
      className="fixed inset-0 cursor-crosshair select-none"
      onClick={() => {
        if (target) fireAndForget(confirmWindowPick());
      }}
      onContextMenu={(e) => {
        e.preventDefault();
        fireAndForget(cancelPick());
      }}
    >
      {target ? (
        <div
          className="pointer-events-none absolute rounded-[3px] outline-2 outline-accent"
          style={{
            left: target.x,
            top: target.y,
            width: target.width,
            height: target.height,
            boxShadow: "0 0 0 9999px rgba(0, 0, 0, 0.45)",
          }}
        >
          <span className="absolute -top-7 left-0 max-w-[70vw] truncate rounded-md bg-accent px-2 py-0.5 text-[12px] font-semibold text-canvas">
            {target.title || "(sans titre)"}
          </span>
        </div>
      ) : (
        <div className="absolute inset-0 bg-black/45" />
      )}
    </div>
  );
}
