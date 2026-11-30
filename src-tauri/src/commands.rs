//! Couche mince : un point d'entrée par commande exposée au frontend.
//!
//! Aucune logique métier ici : on délègue aux modules dédiés (`capture`,
//! `storage`, `settings`…). Cela garde la logique testable hors WebView.

use crate::capture::monitor::{self, MonitorInfo};
use crate::error::AppResult;

/// Vérifie que la liaison front ↔ back est opérationnelle.
#[tauri::command]
pub fn ping() -> String {
    "pong".to_string()
}

/// Liste les moniteurs connectés.
#[tauri::command]
pub fn list_monitors() -> AppResult<Vec<MonitorInfo>> {
    monitor::list()
}

/// Renvoie le moniteur actuellement sous le curseur de la souris.
#[tauri::command]
pub fn monitor_under_cursor() -> AppResult<MonitorInfo> {
    monitor::under_cursor()
}
