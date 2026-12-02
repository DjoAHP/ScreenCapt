import { useCallback, useEffect, useRef, useState } from "react";
import { convertFileSrc } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { hidePreview, openEditor, saveCapture, type CaptureResult } from "../lib/tauri";
import { fireAndForget } from "../lib/async";

/** Délai d'auto-fermeture (ms) : cf. spec Phase 3.3 §4. */
const AUTO_HIDE_MS = 6000;

/**
 * Carte d'aperçu flottant rendue dans la fenêtre `preview`.
 * Deux modes de fermeture : délai (`AUTO_HIDE_MS`) et touche `Échap` ; le
 * survol **suspend** le délai pour laisser le temps d'agir.
 */
function PreviewWindow() {
  const [capture, setCapture] = useState<CaptureResult | null>(null);
  const [saved, setSaved] = useState("");
  const timer = useRef<number | null>(null);

  const hide = useCallback(() => {
    fireAndForget(hidePreview());
  }, []);

  const armAutoHide = useCallback(() => {
    if (timer.current !== null) window.clearTimeout(timer.current);
    timer.current = window.setTimeout(hide, AUTO_HIDE_MS);
  }, [hide]);

  const pauseAutoHide = useCallback(() => {
    if (timer.current !== null) window.clearTimeout(timer.current);
    timer.current = null;
  }, []);

  // Écoute de chaque nouvelle capture.
  useEffect(() => {
    const unlisten = listen<CaptureResult>("capture-completed", (event) => {
      setCapture(event.payload);
      setSaved("");
      armAutoHide();
    });
    return () => {
      fireAndForget(unlisten.then((off) => off()));
    };
  }, [armAutoHide]);

  // `Échap` ferme l'aperçu.
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") hide();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [hide]);

  // Nettoyage du minuteur au démontage.
  useEffect(() => () => pauseAutoHide(), [pauseAutoHide]);

  // Enregistrement dans le dossier configuré. Le fichier temporaire de l'aperçu
  // est simplement copié : la conversion de format viendra au jalon E1.
  const onSave = useCallback(async () => {
    if (!capture) return;
    try {
      const dest = await saveCapture(capture.path);
      // Le backend renvoie un chemin Windows (`C:\...\ScreenCapt-<ts>.png`).
      const name = dest.split(/[\\/]/).pop() ?? dest;
      setSaved(`Enregistré ✓ ${name}`);
      armAutoHide();
    } catch (e) {
      setSaved(`Échec : ${e}`);
    }
  }, [capture, armAutoHide]);

  // Ouvre l'éditeur d'annotation. `open_editor` masque lui-même l'aperçu.
  const onAnnotate = useCallback(() => {
    if (!capture) return;
    fireAndForget(openEditor(capture.path));
  }, [capture]);

  if (!capture) return null;

  return (
    <div
      className="glass-panel m-2 overflow-hidden"
      onMouseEnter={pauseAutoHide}
      onMouseLeave={armAutoHide}
    >
      <header className="flex items-center justify-between gap-2 px-3 py-2 text-[12px]">
        <span className="text-muted">
          <b className="text-ink">Capture</b> · {capture.width} × {capture.height}{" "}
          <span className="ml-1 rounded-full bg-success/15 px-2 py-0.5 text-[11px] text-success">
            Copié ✓
          </span>
        </span>
        <button
          type="button"
          onClick={hide}
          title="Fermer (Échap)"
          aria-label="Fermer l'aperçu"
          className="rounded-md px-1.5 text-muted transition hover:bg-white/10 hover:text-ink"
        >
          ✕
        </button>
      </header>

      <div className="px-3">
        <img
          src={convertFileSrc(capture.path)}
          alt="Aperçu de la capture"
          className="max-h-[180px] w-full rounded-[10px] border border-line object-contain"
        />
      </div>

      <footer className="flex flex-wrap items-center gap-2 p-3">
        <button
          type="button"
          onClick={onSave}
          className="rounded-[10px] bg-accent px-3 py-1.5 text-[12px] font-semibold text-canvas transition hover:brightness-110 active:scale-[0.98]"
        >
          Enregistrer
        </button>
        <button
          type="button"
          onClick={onAnnotate}
          className="rounded-[10px] border border-white/15 bg-white/5 px-3 py-1.5 text-[12px] font-semibold text-ink transition hover:bg-white/10 active:scale-[0.98]"
        >
          Annoter
        </button>
        <button
          type="button"
          disabled
          title="Bientôt — épinglage à l'écran (SP4)"
          className="cursor-not-allowed rounded-[10px] border border-white/15 bg-white/5 px-3 py-1.5 text-[12px] font-semibold text-muted opacity-50"
        >
          Épingler
        </button>
        <button
          type="button"
          onClick={hide}
          className="rounded-[10px] border border-white/15 bg-white/5 px-3 py-1.5 text-[12px] font-semibold text-ink transition hover:bg-white/10 active:scale-[0.98]"
        >
          Fermer
        </button>
        {saved && (
          <span className="ml-auto text-[11px] text-success">{saved}</span>
        )}
      </footer>
    </div>
  );
}

export default PreviewWindow;
