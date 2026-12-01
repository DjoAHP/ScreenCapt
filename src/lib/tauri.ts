// Accès typé au backend Rust (commandes Tauri).
// Un seul endroit qui connaît les noms des commandes : le reste du front
// importe ces fonctions, jamais `invoke` directement.

import { invoke } from "@tauri-apps/api/core";

/** Métadonnées d'un moniteur (miroir de `MonitorInfo` côté Rust). */
export interface MonitorInfo {
  handle: number;
  name: string;
  x: number;
  y: number;
  width: number;
  height: number;
  scale: number;
  is_primary: boolean;
}

/** Résultat d'une capture (miroir de `CaptureResult` côté Rust, jalon C). */
export interface CaptureResult {
  path: string;
  width: number;
  height: number;
}

/** Vérifie la liaison front ↔ back. */
export function ping(): Promise<string> {
  return invoke<string>("ping");
}

/** Liste les moniteurs connectés. */
export function listMonitors(): Promise<MonitorInfo[]> {
  return invoke<MonitorInfo[]>("list_monitors");
}

/** Renvoie le moniteur sous le curseur de la souris. */
export function monitorUnderCursor(): Promise<MonitorInfo> {
  return invoke<MonitorInfo>("monitor_under_cursor");
}

/** Capture le moniteur actif et renvoie le chemin du PNG temporaire. */
export function captureScreen(): Promise<CaptureResult> {
  return invoke<CaptureResult>("capture_screen");
}

/** Capture le moniteur actif et copie l'image dans le presse-papier. */
export function copyScreen(): Promise<[number, number]> {
  return invoke<[number, number]>("copy_screen");
}

/** Masque la fenêtre d'aperçu (Rust détient la fenêtre). */
export function hidePreview(): Promise<void> {
  return invoke<void>("hide_preview");
}

/** Enregistre la capture dans le dossier configuré ; renvoie le chemin final. */
export function saveCapture(path: string): Promise<string> {
  return invoke<string>("save_capture", { path });
}

/** Métadonnées d'une capture déjà enregistrée (miroir de `CaptureFile`). */
export interface CaptureFile {
  path: string;
  name: string;
  width: number;
  height: number;
  size: number;
  modified_ms: number;
}

/** Liste les captures récentes du dossier configuré. */
export function listRecentCaptures(limit = 12): Promise<CaptureFile[]> {
  return invoke<CaptureFile[]>("list_recent_captures", { limit });
}

/** Format de fichier d'export. */
export type ExportFormat = "png" | "jpeg" | "webp";

/** Raccourcis globaux par mode (format accélérateur Tauri). */
export interface Hotkeys {
  screen: string;
  window: string;
  region: string;
}

/** Réglages persistés de l'application. */
export interface Settings {
  save_dir: string;
  format: ExportFormat;
  hotkeys: Hotkeys;
}

/** Lit les réglages persistés côté Rust. */
export function getSettings(): Promise<Settings> {
  return invoke<Settings>("get_settings");
}

/** Écrit les réglages côté Rust (persistance immédiate). */
export function setSettings(settings: Settings): Promise<void> {
  return invoke<void>("set_settings", { settings });
}

/** Fenêtre cible du sélecteur (miroir de `capture::window::WindowInfo`). */
export interface WindowInfo {
  title: string;
  x: number;
  y: number;
  width: number;
  height: number;
}

/** Ouvre le sélecteur de fenêtre au survol. */
export function pickWindow(): Promise<void> {
  return invoke<void>("pick_window");
}

/** Fenêtre sous le curseur (coordonnées locales), ou `null`. */
export function windowTarget(): Promise<WindowInfo | null> {
  return invoke<WindowInfo | null>("window_target");
}

/** Annule la sélection de fenêtre. */
export function cancelWindowPick(): Promise<void> {
  return invoke<void>("cancel_window_pick");
}

/** Valide la sélection : capture la fenêtre surlignée. */
export function confirmWindowPick(): Promise<void> {
  return invoke<void>("confirm_window_pick");
}
