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
  /** Raccourci de bascule de la barre flottante. */
  floating_bar: string;
}

/** Réglages persistés de l'application. */
export interface Settings {
  save_dir: string;
  format: ExportFormat;
  hotkeys: Hotkeys;
  /** Inscrit l'application au démarrage de Windows. */
  autostart: boolean;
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

/** Annule la sélection en cours (Échap ou clic droit), quel que soit le mode. */
export function cancelPick(): Promise<void> {
  return invoke<void>("cancel_pick");
}

/** Valide la sélection : capture la fenêtre surlignée. */
export function confirmWindowPick(): Promise<void> {
  return invoke<void>("confirm_window_pick");
}

/** Infos du sélecteur de zone (miroir de `overlay::RegionInfo`). */
export interface RegionInfo {
  path: string;
  width: number;
  height: number;
  scale: number;
}

/** Coins d'une sélection de zone, en pixels LOGIQUES (CSS) de l'overlay. */
export interface PickCorners {
  x0: number;
  y0: number;
  x1: number;
  y1: number;
}

/** Ouvre le sélecteur de zone (écran gelé). */
export function pickRegion(): Promise<void> {
  return invoke<void>("pick_region");
}

/** Infos de la zone gelée, ou `null` si l'overlay n'est pas en mode zone. */
export function regionInfo(): Promise<RegionInfo | null> {
  return invoke<RegionInfo | null>("region_info");
}

/** Valide la sélection de zone (coins logiques). */
export function confirmRegion(corners: PickCorners): Promise<void> {
  return invoke<void>("confirm_region", { corners });
}

/** Modes proposés par la barre flottante (miroir des clés `modes.rs`). */
export type FloatingBarMode = "screen" | "window" | "region";

/** Masque la barre flottante (bouton Fermer, touche Échap). */
export function hideFloatingBar(): Promise<void> {
  return invoke<void>("hide_floating_bar");
}

/** Masque la barre **puis** déclenche le mode demandé. */
export function floatingBarRun(mode: FloatingBarMode): Promise<void> {
  return invoke<void>("floating_bar_run", { mode });
}

/** Ouvre l'éditeur d'annotation sur l'image `path`. */
export function openEditor(path: string): Promise<void> {
  return invoke<void>("open_editor", { path });
}

/** Masque l'éditeur d'annotation. */
export function hideEditor(): Promise<void> {
  return invoke<void>("hide_editor");
}

/** Copie l'image annotée (PNG aplati) dans le presse-papier. */
export function copyEditedImage(png: Uint8Array): Promise<void> {
  return invoke<void>("copy_edited_image", png);
}

/** Enregistre l'image annotée (PNG aplati) ; renvoie le chemin final. */
export function saveEditedImage(png: Uint8Array): Promise<string> {
  return invoke<string>("save_edited_image", png);
}
