import { useEffect, useState } from "react";
import { convertFileSrc } from "@tauri-apps/api/core";
import {
  // Les noms locaux `captureScreen`/`copyScreen` existent déjà dans le
  // composant (et pilotent l'UI) : on aliase les commandes importées pour
  // éviter toute collision.
  captureScreen as captureScreenCmd,
  copyScreen as copyScreenCmd,
  getSettings,
  listMonitors,
  monitorUnderCursor,
  ping,
  // `setSettings` est aliasé : le nom `setSettings` est déjà pris par le setter
  // d'état React plus bas, et les deux ne doivent pas entrer en collision.
  setSettings as persistSettings,
  type CaptureResult,
  type ExportFormat,
  type MonitorInfo,
  type Settings,
} from "./lib/tauri";

/**
 * Écran de vérification du jalon C (capture d'écran).
 * Il liste les moniteurs détectés et met en avant celui sous le curseur.
 */
function App() {
  const [backend, setBackend] = useState("");
  const [monitors, setMonitors] = useState<MonitorInfo[]>([]);
  const [active, setActive] = useState<MonitorInfo | null>(null);
  const [capture, setCapture] = useState<CaptureResult | null>(null);
  const [copied, setCopied] = useState("");
  const [error, setError] = useState("");
  const [settings, setSettings] = useState<Settings | null>(null);

  // Au montage : on interroge le backend.
  useEffect(() => {
    ping()
      .then(setBackend)
      .catch((e) => setError(String(e)));
    listMonitors()
      .then(setMonitors)
      .catch((e) => setError(String(e)));
    getSettings()
      .then(setSettings)
      .catch((e) => setError(String(e)));
  }, []);

  async function detectUnderCursor() {
    try {
      setActive(await monitorUnderCursor());
      setError("");
    } catch (e) {
      setError(String(e));
    }
  }

  async function captureScreen() {
    try {
      setCapture(await captureScreenCmd());
      setError("");
    } catch (e) {
      setError(String(e));
    }
  }

  async function copyScreen() {
    try {
      const [w, h] = await copyScreenCmd();
      setCopied(`Copié ✓ (${w} × ${h}) — colle avec Ctrl+V dans Paint`);
      setError("");
    } catch (e) {
      setError(String(e));
    }
  }

  const FORMATS: ExportFormat[] = ["png", "jpeg", "webp"];

  async function cycleFormat() {
    if (!settings) return;
    const next = FORMATS[(FORMATS.indexOf(settings.format) + 1) % FORMATS.length];
    const updated = { ...settings, format: next };
    try {
      await persistSettings(updated);
      setSettings(updated);
      setError("");
    } catch (e) {
      setError(String(e));
    }
  }

  return (
    <main className="min-h-full bg-canvas p-6 text-ink">
      <header className="mx-auto max-w-3xl">
        <div className="flex items-center gap-3">
          <img src="/logo.svg" alt="Logo ScreenCapt" className="h-10 w-10" />
          <h1 className="text-2xl font-bold tracking-tight">
            Screen<span className="text-accent">Capt</span>
            <span className="ml-3 align-middle text-[12px] font-normal text-muted">
              Jalon C — Capture écran
            </span>
          </h1>
        </div>
        <p className="mt-1 text-[13px] text-muted">
          Backend : {backend || "…"} · {monitors.length} moniteur(s) détecté(s)
        </p>
      </header>

      <section className="mx-auto mt-6 grid max-w-3xl gap-4 sm:grid-cols-2">
        {monitors.map((m) => (
          <article
            key={m.handle}
            className={`glass-card p-4 ${
              active?.handle === m.handle ? "ring-2 ring-accent" : ""
            }`}
          >
            <div className="flex items-center justify-between">
              <span className="font-semibold">{m.name}</span>
              {m.is_primary && (
                <span className="rounded-full bg-accent/20 px-2 py-0.5 text-[11px] text-accent">
                  Principal
                </span>
              )}
            </div>
            <dl className="mt-3 grid grid-cols-2 gap-x-3 gap-y-1 text-[12px] text-muted">
              <dt>Position</dt>
              <dd className="text-right text-ink">
                {m.x}, {m.y}
              </dd>
              <dt>Taille</dt>
              <dd className="text-right text-ink">
                {m.width} × {m.height}
              </dd>
              <dt>Échelle</dt>
              <dd className="text-right text-ink">
                {Math.round(m.scale * 100)} %
              </dd>
            </dl>
          </article>
        ))}
      </section>

      <div className="mx-auto mt-6 flex max-w-3xl items-center gap-3">
        <button
          type="button"
          onClick={detectUnderCursor}
          className="rounded-[10px] bg-accent px-4 py-2 text-[13px] font-semibold text-canvas transition hover:brightness-110 active:scale-[0.98]"
        >
          Moniteur sous le curseur
        </button>
        <button
          type="button"
          onClick={captureScreen}
          className="rounded-[10px] border border-white/15 bg-white/5 px-4 py-2 text-[13px] font-semibold text-ink transition hover:bg-white/10 active:scale-[0.98]"
        >
          Capturer l'écran (moniteur actif)
        </button>
        <button
          type="button"
          onClick={copyScreen}
          className="rounded-[10px] border border-white/15 bg-white/5 px-4 py-2 text-[13px] font-semibold text-ink transition hover:bg-white/10 active:scale-[0.98]"
        >
          Capturer &amp; copier
        </button>
        {active && (
          <span className="text-[13px] text-success">
            → {active.name} ({Math.round(active.scale * 100)} %)
          </span>
        )}
        {copied && <span className="text-[13px] text-success">{copied}</span>}
      </div>

      {capture && (
        <section className="mx-auto mt-5 max-w-3xl">
          <p className="mb-2 text-[12px] text-muted">
            PNG : {capture.width} × {capture.height} · {capture.path}
          </p>
          <img
            src={convertFileSrc(capture.path)}
            alt="Capture de l'écran principal"
            className="w-full rounded-[10px] border border-white/14"
          />
        </section>
      )}

      {settings && (
        <section className="glass-card mx-auto mt-5 max-w-3xl p-4 text-[13px]">
          <p className="font-semibold">Réglages</p>
          <p className="mt-1 text-muted">Dossier : {settings.save_dir}</p>
          <div className="mt-2 flex items-center gap-3">
            <span className="text-muted">Format : {settings.format}</span>
            <button
              type="button"
              onClick={cycleFormat}
              className="rounded-[10px] border border-white/15 bg-white/5 px-3 py-1 font-semibold transition hover:bg-white/10 active:scale-[0.98]"
            >
              Changer le format
            </button>
          </div>
        </section>
      )}

      {error && (
        <p className="mx-auto mt-4 max-w-3xl text-[13px] text-danger">
          Erreur : {error}
        </p>
      )}
    </main>
  );
}

export default App;
