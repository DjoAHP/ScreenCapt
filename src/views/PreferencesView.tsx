// Préférences : dossier d'enregistrement, format d'export, raccourcis.
import { useEffect, useState, type ReactNode } from "react";
import {
  getSettings,
  setSettings,
  type ExportFormat,
  type Settings,
} from "../lib/tauri";

const FORMATS: ExportFormat[] = ["png", "jpeg", "webp"];

/** Libellé + champ d'une ligne de réglage. */
function Field({ label, hint, children }: {
  label: string;
  hint?: string;
  children: ReactNode;
}) {
  return (
    <label className="block">
      <span className="text-[12px] font-semibold">{label}</span>
      {hint && <span className="ml-2 text-[11px] text-muted">{hint}</span>}
      <span className="mt-1.5 block">{children}</span>
    </label>
  );
}

const inputClass =
  "w-full rounded-[10px] border border-white/12 bg-elevated px-3 py-2 text-[13px] outline-none transition focus:border-accent/60";

export default function PreferencesView() {
  const [draft, setDraft] = useState<Settings | null>(null);
  const [status, setStatus] = useState("");
  const [error, setError] = useState("");

  useEffect(() => {
    getSettings()
      .then((s) => {
        setDraft(s);
        setError("");
      })
      .catch((e) => setError(String(e)));
  }, []);

  if (!draft) {
    return (
      <div className="mx-auto max-w-2xl">
        <h1 className="text-xl font-bold">Préférences</h1>
        <p className="mt-3 text-[12px] text-muted">
          {error ? `Erreur : ${error}` : "Chargement…"}
        </p>
      </div>
    );
  }

  function patch(values: Partial<Settings>) {
    setDraft((d) => (d ? { ...d, ...values } : d));
  }

  function patchHotkey(key: keyof Settings["hotkeys"], value: string) {
    setDraft((d) => (d ? { ...d, hotkeys: { ...d.hotkeys, [key]: value } } : d));
  }

  async function save() {
    // `draft` est déjà non-null ici (retour anticipé plus haut) : on le copie
    // dans une locale pour ne pas dépendre du rétrécissement de type dans une
    // fonction imbriquée.
    const current = draft;
    if (!current) return;
    try {
      await setSettings(current);
      setStatus("Réglages enregistrés.");
      setError("");
    } catch (e) {
      setStatus("");
      setError(String(e));
    }
  }

  return (
    <div className="mx-auto max-w-2xl">
      <h1 className="text-xl font-bold">Préférences</h1>
      <p className="mt-0.5 text-[12px] text-muted">
        Enregistrement et raccourcis
      </p>

      <div className="mt-5 space-y-4 rounded-[14px] border border-white/10 bg-white/[0.03] p-5">
        <label className="flex cursor-pointer items-start gap-2.5">
          <input
            type="checkbox"
            className="mt-0.5 size-4 accent-accent"
            checked={draft.autostart}
            onChange={(e) => patch({ autostart: e.target.checked })}
          />
          <span className="text-[12px] font-semibold">
            Lancer ScreenCapt au démarrage de Windows
            <span className="ml-2 text-[11px] font-normal text-muted">
              démarre dans la zone de notification
            </span>
          </span>
        </label>

        <Field label="Dossier d'enregistrement" hint="chemin complet">
          <input
            className={inputClass}
            value={draft.save_dir}
            onChange={(e) => patch({ save_dir: e.target.value })}
            spellCheck={false}
          />
        </Field>

        <Field label="Format d'export">
          <select
            className={inputClass}
            value={draft.format}
            onChange={(e) => patch({ format: e.target.value as ExportFormat })}
          >
            {FORMATS.map((f) => (
              <option key={f} value={f}>
                {f.toUpperCase()}
              </option>
            ))}
          </select>
        </Field>

        <Field label="Raccourci — Écran" hint="appliqué immédiatement">
          <input
            className={inputClass}
            value={draft.hotkeys.screen}
            onChange={(e) => patchHotkey("screen", e.target.value)}
            spellCheck={false}
          />
        </Field>

        <Field label="Raccourci — Fenêtre" hint="appliqué immédiatement">
          <input
            className={inputClass}
            value={draft.hotkeys.window}
            onChange={(e) => patchHotkey("window", e.target.value)}
            spellCheck={false}
          />
        </Field>

        <Field label="Raccourci — Zone" hint="appliqué immédiatement">
          <input
            className={inputClass}
            value={draft.hotkeys.region}
            onChange={(e) => patchHotkey("region", e.target.value)}
            spellCheck={false}
          />
        </Field>

        <Field label="Raccourci — Barre flottante" hint="appliqué immédiatement">
          <input
            className={inputClass}
            value={draft.hotkeys.floating_bar}
            onChange={(e) => patchHotkey("floating_bar", e.target.value)}
            spellCheck={false}
          />
        </Field>
      </div>

      <div className="mt-4 flex items-center gap-3">
        <button
          type="button"
          onClick={save}
          className="rounded-[10px] bg-accent px-4 py-2 text-[13px] font-semibold text-canvas transition hover:brightness-110 active:scale-[0.98]"
        >
          Enregistrer
        </button>
        {status && <span className="text-[12px] text-success">{status}</span>}
        {error && <span className="text-[12px] text-danger">Erreur : {error}</span>}
      </div>

      <p className="mt-4 text-[11px] text-muted">
        Les raccourcis utilisent la syntaxe des « accélérateurs » (ex.
        <code className="mx-1 rounded bg-white/10 px-1">Ctrl+Shift+1</code>).
      </p>
    </div>
  );
}
