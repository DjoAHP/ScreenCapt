//! ScreenCapt — composition de l'application Tauri.
//!
//! Ce module assemble les plugins, l'état partagé et les commandes. La logique
//! vit dans des modules dédiés (voir `docs/.../phase3-1-architecture.md`) afin
//! de rester testable indépendamment de la WebView.

mod capture;
mod commands;

#[allow(dead_code)] // Variantes prévues pour les jalons suivants.
mod error;
#[allow(dead_code)] // Noms d'événements branchés au jalon D (aperçu/raccourcis).
mod events;

/// Point d'entrée appelé par `main.rs` et par le runtime mobile de Tauri.
#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![
            commands::ping,
            commands::list_monitors,
            commands::monitor_under_cursor,
            commands::capture_primary_screen,
        ])
        .run(tauri::generate_context!())
        .expect("erreur au lancement de ScreenCapt");
}
