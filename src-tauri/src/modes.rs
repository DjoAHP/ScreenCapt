//! Modes de capture : **source unique** (clé stable + déclenchement).
//!
//! Les raccourcis (`hotkeys.rs`), le menu du tray (`tray.rs`) et la barre
//! flottante (`floating_bar_run`) déclenchent tous un mode par `trigger` : une
//! seule logique à maintenir. Le mode « barre flottante » n'est **pas** un mode
//! de capture : il est géré à part (bascule, cf. `hotkeys.rs`).

use tauri::AppHandle;

use crate::error::{AppError, AppResult};

/// Clés stables des modes de capture.
pub const SCREEN: &str = "screen";
pub const WINDOW: &str = "window";
pub const REGION: &str = "region";

/// Déclenche le flux du mode demandé.
///
/// - [`SCREEN`] : capture du moniteur actif + aperçu ;
/// - [`WINDOW`] : ouverture du sélecteur de fenêtre ;
/// - [`REGION`] : ouverture du sélecteur de zone.
///
/// Tout autre mode est une erreur (contrat interne).
pub fn trigger(app: &AppHandle, mode: &str) -> AppResult<()> {
    match mode {
        SCREEN => crate::commands::capture_screen_and_show(app).map(|_| ()),
        WINDOW => crate::overlay::show_window(app),
        REGION => crate::overlay::show_region(app),
        other => Err(AppError::Message(format!(
            "Mode de capture inconnu : « {other} »"
        ))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mode_keys_are_distinct_and_non_empty() {
        assert!(!SCREEN.is_empty());
        assert_ne!(SCREEN, WINDOW);
        assert_ne!(WINDOW, REGION);
        assert_ne!(SCREEN, REGION);
    }
}
