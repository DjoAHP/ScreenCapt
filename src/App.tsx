import { useState } from "react";
import { invoke } from "@tauri-apps/api/core";

/**
 * Écran « Fondations » (Jalon A).
 * Il vérifie la liaison front ↔ back : le bouton appelle la commande Rust
 * `ping`, qui doit répondre « pong ».
 */
function App() {
  const [pong, setPong] = useState<string>("");
  const [error, setError] = useState<string>("");

  async function testBackend() {
    try {
      const res = await invoke<string>("ping");
      setPong(res);
      setError("");
    } catch (e) {
      setError(String(e));
      setPong("");
    }
  }

  return (
    <main className="flex min-h-full items-center justify-center bg-canvas p-6">
      <section className="glass-card w-[440px] p-6">
        <h1 className="text-2xl font-bold tracking-tight text-ink">
          Screen<span className="text-accent">Capt</span>
        </h1>
        <p className="mt-1 text-[13px] text-muted">
          Fondations — Jalon A
        </p>

        <button
          type="button"
          onClick={testBackend}
          className="mt-5 rounded-[10px] bg-accent px-4 py-2 text-[13px] font-semibold text-canvas transition hover:brightness-110 active:scale-[0.98]"
        >
          Tester le backend
        </button>

        {pong && (
          <p className="mt-4 text-[13px] text-success">
            Backend : {pong} ✓
          </p>
        )}
        {error && (
          <p className="mt-4 text-[13px] text-danger">Erreur : {error}</p>
        )}
      </section>
    </main>
  );
}

export default App;
