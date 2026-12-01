//! Sélecteur de fenêtre au survol (jalon F, F1).
//!
//! L'overlay est une fenêtre Tauri **transparente**, sans décorations, au-dessus
//! de tout, dimensionnée sur le **moniteur sous le curseur** au moment de
//! l'ouverture. La logique Win32 vit dans `capture::window` ; ici on ne fait que
//! positionner/afficher la fenêtre et traduire la cible en coordonnées locales.

use std::sync::Mutex;

use tauri::{AppHandle, Manager, PhysicalPosition, PhysicalSize};

use crate::capture::monitor::{self, MonitorInfo};
use crate::capture::window::{self, Bounds, WindowInfo};
use crate::error::{AppError, AppResult};

/// Message du verrou empoisonné (un seul point de vérité).
const LOCK_ERR: &str = "verrou du sélecteur empoisonné";

/// Moniteur couvert par l'overlay, figé à l'ouverture.
///
/// On ne le recalcule pas pendant la sélection : couvrir le moniteur du curseur
/// suffit et évite un suivi coûteux. `None` = overlay fermé.
#[derive(Default)]
pub struct PickerState(Mutex<Option<MonitorInfo>>);

/// Ouvre l'overlay sur le moniteur sous le curseur.
pub fn show(app: &AppHandle) -> AppResult<()> {
    let monitor = monitor::under_cursor()?;
    let window = app
        .get_webview_window("overlay")
        .ok_or_else(|| AppError::Message("Fenêtre « overlay » introuvable.".into()))?;

    window
        .set_position(PhysicalPosition::new(monitor.x, monitor.y))
        .map_err(|e| AppError::Message(format!("overlay position : {e}")))?;
    window
        .set_size(PhysicalSize::new(
            monitor.width.max(1) as u32,
            monitor.height.max(1) as u32,
        ))
        .map_err(|e| AppError::Message(format!("overlay taille : {e}")))?;

    {
        let state = app.state::<PickerState>();
        *state.0.lock().expect(LOCK_ERR) = Some(monitor);
    }

    window
        .show()
        .map_err(|e| AppError::Message(format!("overlay show : {e}")))?;
    window
        .set_focus()
        .map_err(|e| AppError::Message(format!("overlay focus : {e}")))?;
    Ok(())
}

/// Ferme l'overlay.
pub fn hide(app: &AppHandle) -> AppResult<()> {
    let state = app.state::<PickerState>();
    *state.0.lock().expect(LOCK_ERR) = None;

    if let Some(window) = app.get_webview_window("overlay") {
        window
            .hide()
            .map_err(|e| AppError::Message(format!("overlay hide : {e}")))?;
    }
    Ok(())
}

/// Fenêtre sous le curseur, en coordonnées **locales logiques** de l'overlay.
///
/// `None` quand aucune fenêtre n'est sélectionnable (bureau, barre des tâches…) :
/// ce n'est **pas** une erreur, le front ne dessine simplement rien.
pub fn target(app: &AppHandle) -> AppResult<Option<WindowInfo>> {
    let monitor = {
        // `state` doit vivre dans une locale : `MutexGuard` emprunte le `State`.
        let state = app.state::<PickerState>();
        let guard = state.0.lock().expect(LOCK_ERR);
        guard.clone()
    };

    let Some(monitor) = monitor else {
        return Ok(None);
    };

    match window::under_cursor() {
        Ok(info) => {
            let local = window::to_local(
                Bounds {
                    x: info.x,
                    y: info.y,
                    width: info.width,
                    height: info.height,
                },
                monitor.x,
                monitor.y,
                monitor.scale,
            );
            Ok(Some(WindowInfo {
                title: info.title,
                x: local.x,
                y: local.y,
                width: local.width,
                height: local.height,
            }))
        }
        Err(_) => Ok(None),
    }
}
