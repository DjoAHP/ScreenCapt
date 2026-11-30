//! Couche mince : un point d'entrée par commande exposée au frontend.
//!
//! Aucune logique métier ici : on délègue aux modules dédiés (capture,
//! storage, settings…). Cela garde la logique testable hors WebView.

/// Vérifie que la liaison front ↔ back est opérationnelle.
#[tauri::command]
pub fn ping() -> String {
    "pong".to_string()
}
