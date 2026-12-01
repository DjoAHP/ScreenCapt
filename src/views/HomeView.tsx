// Accueil : capture rapide (Écran en SP1) + grille des captures récentes.
import { useCallback, useEffect, useState } from "react";
import { convertFileSrc } from "@tauri-apps/api/core";
import { revealItemInDir } from "@tauri-apps/plugin-opener";
import {
  captureScreen,
  getSettings,
  listRecentCaptures,
  pickRegion,
  pickWindow,
  type CaptureFile,
  type Settings,
} from "../lib/tauri";

/** Taille lisible (Ko / Mo) pour le pied de vignette. */
function formatSize(bytes: number): string {
  if (bytes < 1024) return `${bytes} o`;
  if (bytes < 1024 * 1024) return `${Math.round(bytes / 1024)} Ko`;
  return `${(bytes / (1024 * 1024)).toFixed(1)} Mo`;
}

/** Extension en majuscules pour l'étiquette de vignette. */
function extension(name: string): string {
  const dot = name.lastIndexOf(".");
  return dot >= 0 ? name.slice(dot + 1).toUpperCase() : "";
}

export default function HomeView() {
  const [settings, setSettings] = useState<Settings | null>(null);
  const [files, setFiles] = useState<CaptureFile[]>([]);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");

  const refresh = useCallback(async () => {
    try {
      setFiles(await listRecentCaptures(12));
      setError("");
    } catch (e) {
      setError(String(e));
    }
  }, []);

  useEffect(() => {
    getSettings().then(setSettings).catch((e) => setError(String(e)));
    refresh();
  }, [refresh]);

  async function quickCapture() {
    setBusy(true);
    try {
      // Déclenche la capture + l'aperçu flottant ; l'enregistrement se fait
      // ensuite depuis l'aperçu (bouton Enregistrer).
      await captureScreen();
      setError("");
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  }

  const shortcuts = settings?.hotkeys;

  return (
    <div className="mx-auto max-w-5xl">
      <h1 className="text-xl font-bold">Accueil</h1>
      <p className="mt-0.5 text-[12px] text-muted">
        Capture rapide et dernières captures
      </p>

      {/* Cartes de capture. Écran, Fenêtre et Zone actifs en SP1. */}
      <div className="mt-5 grid gap-3 sm:grid-cols-3">
        <button
          type="button"
          onClick={() => void pickRegion().catch((e) => setError(String(e)))}
          className="rounded-[14px] border border-white/12 bg-white/5 p-3.5 text-left transition hover:border-accent/50 hover:bg-accent/10 active:scale-[0.99]"
        >
          <span className="block text-[13px] font-semibold">Zone</span>
          <span className="text-[11px] text-muted">{shortcuts?.region ?? "—"}</span>
        </button>

        <button
          type="button"
          onClick={() => void pickWindow().catch((e) => setError(String(e)))}
          className="rounded-[14px] border border-white/12 bg-white/5 p-3.5 text-left transition hover:border-accent/50 hover:bg-accent/10 active:scale-[0.99]"
        >
          <span className="block text-[13px] font-semibold">Fenêtre</span>
          <span className="text-[11px] text-muted">{shortcuts?.window ?? "—"}</span>
        </button>

        <button
          type="button"
          onClick={quickCapture}
          disabled={busy}
          className="rounded-[14px] border border-white/12 bg-white/5 p-3.5 text-left transition hover:border-accent/50 hover:bg-accent/10 active:scale-[0.99] disabled:opacity-60"
        >
          <span className="block text-[13px] font-semibold">Écran</span>
          <span className="text-[11px] text-muted">
            {shortcuts?.screen ?? "—"}
            {busy ? " · capture…" : ""}
          </span>
        </button>
      </div>

      <div className="mt-6 flex items-center justify-between">
        <h2 className="text-[11px] font-semibold uppercase tracking-wider text-muted">
          Captures récentes
        </h2>
        <button
          type="button"
          onClick={refresh}
          className="rounded-lg border border-white/12 bg-white/5 px-3 py-1 text-[12px] transition hover:bg-white/10"
        >
          Rafraîchir
        </button>
      </div>

      {files.length === 0 ? (
        <p className="mt-4 rounded-[12px] border border-dashed border-white/12 p-6 text-center text-[12px] text-muted">
          Aucune capture pour l'instant. Utilise la carte « Écran » ci-dessus.
        </p>
      ) : (
        <div className="mt-3 grid grid-cols-2 gap-3 sm:grid-cols-4">
          {files.map((file) => (
            <button
              key={file.path}
              type="button"
              title={`Ouvrir l'emplacement de ${file.name}`}
              onClick={() => revealItemInDir(file.path).catch((e) => setError(String(e)))}
              className="overflow-hidden rounded-[11px] border border-white/10 bg-white/[0.04] text-left transition hover:border-accent/40"
            >
              <img
                src={convertFileSrc(file.path)}
                alt={file.name}
                className="h-20 w-full object-cover"
              />
              <span className="block px-2 py-1.5 text-[10px] text-muted">
                {file.width}×{file.height} · {formatSize(file.size)} · {extension(file.name)}
              </span>
            </button>
          ))}
        </div>
      )}

      {error && <p className="mt-4 text-[12px] text-danger">Erreur : {error}</p>}
    </div>
  );
}
