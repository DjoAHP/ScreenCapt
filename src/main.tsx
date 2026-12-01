import React from "react";
import ReactDOM from "react-dom/client";
import { getCurrentWindow } from "@tauri-apps/api/window";
import MainWindow from "./windows/MainWindow";
import PreviewWindow from "./windows/PreviewWindow";
import "./index.css";

// `label` est fourni au démarrage par Tauri (aucun IPC).
const label = getCurrentWindow().label;

// La fenêtre d'aperçu doit laisser voir le bureau à travers (coin arrondi).
if (label === "preview") {
  document.documentElement.classList.add("window-preview");
}

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    {label === "preview" ? <PreviewWindow /> : <MainWindow />}
  </React.StrictMode>,
);
