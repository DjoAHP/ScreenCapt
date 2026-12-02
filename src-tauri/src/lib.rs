//! ScreenCapt — composition de l'application Tauri.
//!
//! Ce module assemble les plugins, l'état partagé et les commandes. La logique
//! vit dans des modules dédiés (voir `docs/.../phase3-1-architecture.md`) afin
//! de rester testable indépendamment de la WebView.

mod autostart;
mod capture;
mod clipboard;
mod commands;
mod editor;

#[allow(dead_code)] // Variantes prévues pour les jalons suivants.
mod error;
#[allow(dead_code)] // Noms d'événements branchés au jalon D (aperçu/raccourcis).
mod events;
mod floating;
mod hotkeys;
mod modes;
mod overlay;
mod preview;
mod settings;
mod storage;
mod tray;

use tauri::Manager;

/// Logo embarqué dans le binaire. `include_bytes!` lit le fichier **à la
/// compilation** et l'intègre : l'icône ne dépend donc pas de fichiers externes
/// au runtime.
const WINDOW_ICON: &[u8] = include_bytes!("../icons/128x128.png");

/// Point d'entrée appelé par `main.rs` et par le runtime mobile de Tauri.
#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        // L'état du sélecteur (jalon F) est enregistré **sur le Builder**, donc
        // avant la création des fenêtres. Tauri crée les fenêtres déclarées
        // dans `tauri.conf.json` (et lance le chargement de leur WebView) AVANT
        // d'appeler `setup()` : l'`overlay` préchargé pouvait ainsi invoquer
        // `region_info` avant que l'état n'existe, ce qui paniquait
        // (« state() called before manage() »). Enregistré ici, l'état est placé
        // dans l'`AppManager` avant toute fenêtre : plus aucune course.
        .manage(crate::overlay::PickerState::default())
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            // Une 2e instance a été détectée puis fermée : on remonte la nôtre.
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.show();
                let _ = window.set_focus();
            }
        }))
        .plugin(tauri_plugin_store::Builder::default().build())
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .plugin(tauri_plugin_opener::init())
        // Démarrage automatique : l'argument `--autostart` est accolé à
        // l'exécutable inscrit au démarrage, pour distinguer ce lancement.
        .plugin(
            tauri_plugin_autostart::Builder::new()
                .arg(crate::autostart::ARG)
                .build(),
        )
        .setup(|app| {
            // Les fenêtres déclarées dans `tauri.conf.json` existent déjà ici.
            if let Some(window) = app.get_webview_window("main") {
                // Titre « ScreenCapt vX.X.X ». La version vient de `package.json`
                // (référencé par `version` dans `tauri.conf.json`).
                let version = app.package_info().version.to_string();
                window.set_title(&format!("ScreenCapt v{version}"))?;

                // Remplace l'icône par défaut (Tauri) par notre logo.
                let icon = tauri::image::Image::from_bytes(WINDOW_ICON)?;
                window.set_icon(icon)?;

                // La fenêtre principale ne doit jamais apparaître dans une
                // capture d'écran de l'application (WDA_EXCLUDEFROMCAPTURE).
                let _ = window.set_content_protected(true);

                // Lancement manuel → afficher la fenêtre. Lancement automatique
                // (argument `--autostart` posé par Windows) → rester caché dans
                // la zone de notification, sans flash visuel.
                if !crate::autostart::launched_at_startup() {
                    window.show()?;
                    window.set_focus()?;
                }
            }

            // Icône de la barre système + menu (jalon B2).
            crate::tray::init(app)?;

            // Autorise dès le démarrage le dossier d'enregistrement configuré,
            // pour que les vignettes (protocole `asset://`) s'affichent même si
            // l'utilisateur a choisi un dossier hors `$PICTURE` lors d'une
            // session précédente.
            let settings = crate::settings::Settings::load_or_default(app.handle());
            let _ = app
                .asset_protocol_scope()
                .allow_directory(&settings.save_dir, true);

            // Auto-réparation : ré-aligne le registre sur l'état voulu à chaque
            // démarrage. Un échec (droits, etc.) ne bloque jamais le lancement.
            let _ = crate::autostart::apply(app.handle(), settings.autostart);

            // Raccourcis globaux (jalon D4).
            crate::hotkeys::init(app)?;

            Ok(())
        })
        // Fermer `main` ou `editor` la **cache** au lieu de la détruire.
        //
        // `main` : l'application vit dans la zone de notification ; la détruire
        // la rendait irrécupérable (`get_webview_window("main")` renvoyait
        // `None`) et les entrées « Ouvrir ScreenCapt » / « Préférences » du menu
        // ne faisaient plus rien. La cacher permet au tray de la remontrer.
        //
        // `editor` : comme l'`overlay`/`preview`, c'est une fenêtre PRÉCHARGÉE
        // dont l'écouteur `editor-opened` n'est branché qu'au montage. La
        // détruire en la fermant la rendait impossible à rouvrir
        // (`get_webview_window("editor")` → `None`). La cacher la conserve
        // prête. C'est la seule autre fenêtre à `decorations: true`.
        //
        // « Quitter » n'est pas concerné : `app.exit(0)` passe par
        // `request_exit`, pas par cet événement.
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event
                && matches!(window.label(), "main" | "editor")
            {
                api.prevent_close();
                let _ = window.hide();
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::ping,
            commands::list_monitors,
            commands::monitor_under_cursor,
            commands::capture_screen,
            commands::copy_screen,
            commands::hide_preview,
            commands::hide_floating_bar,
            commands::floating_bar_run,
            commands::save_capture,
            commands::list_recent_captures,
            commands::pick_window,
            commands::window_target,
            commands::cancel_pick,
            commands::confirm_window_pick,
            commands::pick_region,
            commands::region_info,
            commands::confirm_region,
            commands::get_settings,
            commands::set_settings,
            commands::open_editor,
            commands::hide_editor,
            commands::copy_edited_image,
            commands::save_edited_image,
        ])
        .run(tauri::generate_context!())
        .expect("erreur au lancement de ScreenCapt");
}
