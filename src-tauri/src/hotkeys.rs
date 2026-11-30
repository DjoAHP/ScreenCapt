//! Raccourcis clavier globaux (jalon D).
//!
//! Un seul raccourci est actif : la capture d'écran (`settings.hotkeys.screen`,
//! par défaut `Ctrl+Shift+1`). Les raccourcis fenêtre et zone seront branchés
//! aux jalons F et G.
//!
//! L'enregistrement se fait **côté Rust** : aucune capability JS n'est requise,
//! et le raccourci est actif même quand ScreenCapt est en arrière-plan.

use tauri::{App, Manager};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};

use crate::settings::Settings;

/// Enregistre les raccourcis globaux à partir des réglages persistés.
pub fn init(app: &App) -> tauri::Result<()> {
    let accelerator = Settings::load_or_default(app.app_handle()).hotkeys.screen;

    let result = app.global_shortcut().on_shortcut(
        accelerator.as_str(),
        move |app, _shortcut, event| {
            // Déclenchement à l'**appui** uniquement (évite le doublon relâchement).
            if event.state == ShortcutState::Pressed {
                if let Err(e) = crate::commands::capture_screen_and_show(app) {
                    eprintln!("Capture via raccourci impossible : {e}");
                }
            }
        },
    );

    // Un raccourci déjà pris par une autre application ne doit pas empêcher le
    // démarrage : on journalise et on continue.
    if let Err(e) = result {
        eprintln!("Raccourci « {accelerator} » non enregistré : {e}");
    }

    Ok(())
}
