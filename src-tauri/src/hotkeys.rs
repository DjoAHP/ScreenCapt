//! Raccourcis clavier globaux (jalon D, étendu en E5, F4 puis G4).
//!
//! Un raccourci **par mode** de capture (`screen`, `window`, `region`) — les
//! clés vivent dans `modes.rs`. L'enregistrement se fait **côté Rust** : aucune
//! capability JS requise et le raccourci est actif même en arrière-plan.

use std::collections::HashMap;
use std::sync::Mutex;

use tauri::{App, AppHandle, Manager};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};

use crate::modes;
use crate::settings::Settings;

/// Mode **spécial** : bascule de la barre flottante. Ce n'est **pas** un mode de
/// capture — il n'est donc pas dans `modes.rs`.
pub const MODE_FLOATING_BAR: &str = "floating_bar";

/// Accélérateur actuellement enregistré **par mode**.
#[derive(Default)]
pub struct ActiveHotkeys(Mutex<HashMap<&'static str, String>>);

/// Enregistre les raccourcis au démarrage (écran + fenêtre + zone + barre).
pub fn init(app: &App) -> tauri::Result<()> {
    let handle = app.app_handle();
    app.manage(ActiveHotkeys::default());
    let settings = Settings::load_or_default(handle);
    apply(handle, modes::SCREEN, &settings.hotkeys.screen);
    apply(handle, modes::WINDOW, &settings.hotkeys.window);
    apply(handle, modes::REGION, &settings.hotkeys.region);
    apply(handle, MODE_FLOATING_BAR, &settings.hotkeys.floating_bar);
    Ok(())
}

/// (Ré)enregistre le raccourci d'un mode donné.
///
/// Idempotent : si l'accélérateur est déjà actif pour ce mode, on ne fait rien.
/// Sinon on retire l'ancien **du même mode** avant d'installer le nouveau, pour
/// ne jamais laisser deux raccourcis actifs sur un même mode.
pub fn apply(app: &AppHandle, mode: &'static str, accelerator: &str) {
    let state = app.state::<ActiveHotkeys>();
    let mut map = state.0.lock().expect("verrou des raccourcis empoisonné");

    if map.get(mode).map(String::as_str) == Some(accelerator) {
        return;
    }

    let manager = app.global_shortcut();
    if let Some(old) = map.remove(mode) {
        if let Err(e) = manager.unregister(old.as_str()) {
            eprintln!("Ancien raccourci « {old} » non retiré : {e}");
        }
    }

    // Closure **inline** : c'est ce qui permet à Rust d'inférer le type de
    // `event`. Un raccourci déjà pris par une autre application ne doit pas
    // bloquer : on journalise et on continue (le réglage reste enregistré).
    match manager.on_shortcut(accelerator, move |app, _shortcut, event| {
        if event.state != ShortcutState::Pressed {
            return;
        }
        // La barre flottante est une **bascule** ; les autres modes sont des
        // captures (une seule source : `modes::trigger`).
        let result = if mode == MODE_FLOATING_BAR {
            crate::floating::toggle(app)
        } else {
            crate::modes::trigger(app, mode)
        };
        if let Err(e) = result {
            eprintln!("Action « {mode} » via raccourci impossible : {e}");
        }
    }) {
        Ok(()) => {
            map.insert(mode, accelerator.to_string());
        }
        Err(e) => eprintln!("Raccourci « {accelerator} » non enregistré : {e}"),
    }
}
