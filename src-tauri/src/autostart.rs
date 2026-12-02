//! Démarrage automatique avec Windows (SP1).
//!
//! Le plugin officiel `tauri-plugin-autostart` gère l'inscription dans les
//! programmes lancés à l'ouverture de session. Ce module fournit l'argument de
//! lancement (`--autostart`, ajouté par le plugin à l'exécutable inscrit), la
//! détection de ce lancement (pour rester caché) et une application idempotente
//! de l'état voulu au registre.

use crate::error::{AppError, AppResult};
use tauri_plugin_autostart::ManagerExt;

/// Argument ajouté par le plugin à l'exécutable inscrit au démarrage.
pub const ARG: &str = "--autostart";

/// Indique si `ARG` figure parmi les arguments (fonction pure, testable).
fn parse_arg(args: impl Iterator<Item = String>) -> bool {
    args.into_iter().any(|a| a == ARG)
}

/// Vrai si l'application a été lancée par Windows (et non manuellement).
pub fn launched_at_startup() -> bool {
    parse_arg(std::env::args())
}

/// Inscrit (`true`) ou retire (`false`) l'application des programmes lancés à
/// l'ouverture de session. Idempotent.
pub fn apply(app: &tauri::AppHandle, enabled: bool) -> AppResult<()> {
    let manager = app.autolaunch();
    let result = if enabled {
        manager.enable()
    } else {
        manager.disable()
    };
    result.map_err(|e| AppError::Message(format!("Démarrage automatique : {e}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_autostart_argument() {
        let args = vec!["screencapt.exe".to_string(), ARG.to_string()];
        assert!(parse_arg(args.into_iter()));
    }

    #[test]
    fn ignores_other_arguments() {
        let args = vec!["screencapt.exe".to_string(), "--other".to_string()];
        assert!(!parse_arg(args.into_iter()));
    }

    #[test]
    fn detects_argument_in_any_position() {
        let args = vec![ARG.to_string(), "x".to_string(), "y".to_string()];
        assert!(parse_arg(args.into_iter()));
    }
}
