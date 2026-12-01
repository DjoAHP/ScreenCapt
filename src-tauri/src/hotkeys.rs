//! Raccourcis clavier globaux (jalon D, étendu en E5).
//!
//! Un seul raccourci est actif : la capture d'écran (`settings.hotkeys.screen`).
//! Les raccourcis fenêtre et zone seront branchés aux jalons F et G.
//!
//! L'enregistrement se fait **côté Rust** : aucune capability JS n'est requise,
//! et le raccourci est actif même quand ScreenCapt est en arrière-plan.

use std::sync::Mutex;

use tauri::{App, AppHandle, Manager};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};

use crate::settings::Settings;

/// Raccourci actuellement enregistré (évite un doublon à l'enregistrement).
#[derive(Default)]
pub struct ActiveHotkey(Mutex<Option<String>>);

/// Enregistre le raccourci de capture d'écran au démarrage.
pub fn init(app: &App) -> tauri::Result<()> {
    app.manage(ActiveHotkey::default());
    let accelerator = Settings::load_or_default(app.app_handle()).hotkeys.screen;
    apply(app.app_handle(), &accelerator);
    Ok(())
}

/// (Ré)enregistre le raccourci de capture d'écran.
///
/// Idempotent : si l'accélérateur est déjà actif, on ne fait rien (l'API refuse
/// d'enregistrer deux fois le même raccourci). Sinon on retire l'ancien avant
/// d'installer le nouveau, pour ne jamais laisser deux raccourcis actifs.
pub fn apply(app: &AppHandle, accelerator: &str) {
    let state = app.state::<ActiveHotkey>();
    let mut current = state.0.lock().expect("verrou du raccourci empoisonné");

    if current.as_deref() == Some(accelerator) {
        return;
    }

    let manager = app.global_shortcut();
    if let Some(old) = current.take() {
        if let Err(e) = manager.unregister(old.as_str()) {
            eprintln!("Ancien raccourci « {old} » non retiré : {e}");
        }
    }

    // Le closure est **inline** dans `on_shortcut` : c'est ce qui permet à Rust
    // d'inférer le type de `event` (un `let handler = |...|` perd ce contexte).
    // Un raccourci déjà pris par une autre application ne doit pas bloquer :
    // on journalise et on continue (le réglage reste enregistré côté store).
    match manager.on_shortcut(accelerator, move |app, _shortcut, event| {
        // Déclenchement à l'**appui** uniquement (évite le doublon relâchement).
        if event.state == ShortcutState::Pressed {
            if let Err(e) = crate::commands::capture_screen_and_show(app) {
                eprintln!("Capture via raccourci impossible : {e}");
            }
        }
    }) {
        Ok(()) => *current = Some(accelerator.to_string()),
        Err(e) => eprintln!("Raccourci « {accelerator} » non enregistré : {e}"),
    }
}
