import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";
import tailwindcss from "@tailwindcss/vite";
// @ts-expect-error type error without @types/node package
import process from "node:process";

const host = process.env.TAURI_DEV_HOST;

// https://vite.dev/config/
export default defineConfig(() => ({
  plugins: [react(), tailwindcss()],

  // Options Vite adaptées à Tauri (uniquement actives en `tauri dev`/`tauri build`)
  //
  // 1. évite que Vite masque les erreurs Rust
  clearScreen: false,
  // 2. Tauri attend un port fixe : échouer si le port est occupé
  server: {
    port: 1420,
    strictPort: true,
    host: host || false,
    hmr: host
      ? {
          protocol: "ws",
          host,
          port: 1421,
        }
      : undefined,
    watch: {
      // 3. ne pas surveiller `src-tauri` (rechargé par le compilateur Rust)
      ignored: ["**/src-tauri/**"],
    },
  },
}));
