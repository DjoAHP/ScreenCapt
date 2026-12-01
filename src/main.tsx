import React from "react";
import ReactDOM from "react-dom/client";
import { getCurrentWindow } from "@tauri-apps/api/window";
import MainWindow from "./windows/MainWindow";
import OverlayWindow from "./windows/OverlayWindow";
import PreviewWindow from "./windows/PreviewWindow";
import "./index.css";

// `label` est fourni au démarrage par Tauri (aucun IPC).
const label = getCurrentWindow().label;

// Fonds transparents : aperçu (carte arrondie) et overlay (surbrillance seule).
if (label === "preview") {
  document.documentElement.classList.add("window-preview");
}
if (label === "overlay") {
  document.documentElement.classList.add("window-overlay");
}

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    {label === "preview" ? (
      <PreviewWindow />
    ) : label === "overlay" ? (
      <OverlayWindow />
    ) : (
      <MainWindow />
    )}
  </React.StrictMode>,
);
