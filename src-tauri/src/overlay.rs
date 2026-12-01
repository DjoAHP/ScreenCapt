//! Sélecteur de l'overlay : fenêtre de capture (jalon F) **et** de zone (jalon G).
//!
//! Une seule fenêtre Tauri (`overlay`), transparente, sans décorations,
//! au-dessus de tout, dimensionnée sur le **moniteur sous le curseur**. Le mode
//! courant est porté par `PickerState` :
//! - `Picker::Window` : suivre la fenêtre sous le curseur (logique Win32 dans
//!   `capture::window`) ;
//! - `Picker::Region` : afficher l'**écran gelé** et recadrer la sélection
//!   (logique pure dans `capture::region`).

use std::path::PathBuf;
use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize};

use crate::capture::encode;
use crate::capture::monitor::{self, MonitorInfo};
use crate::capture::region;
use crate::capture::window::{self, Bounds, WindowInfo};
use crate::capture::{self, CaptureImage};
use crate::error::{AppError, AppResult};

/// Message du verrou empoisonné (un seul point de vérité).
const LOCK_ERR: &str = "verrou du sélecteur empoisonné";

/// Mode courant du sélecteur, figé à l'ouverture.
enum Picker {
    /// Sélection de fenêtre au survol (jalon F).
    Window(MonitorInfo),
    /// Sélection de zone sur un écran gelé (jalon G).
    Region {
        monitor: MonitorInfo,
        image: CaptureImage,
        display: PathBuf,
    },
}

/// État partagé du sélecteur. `None` = overlay fermé.
#[derive(Default)]
pub struct PickerState(Mutex<Option<Picker>>);

/// Informations transmises au front pour afficher la zone gelée.
#[derive(Debug, Clone, Serialize)]
pub struct RegionInfo {
    pub path: String,
    pub width: i32,
    pub height: i32,
    pub scale: f64,
}

/// Coins de la sélection, en pixels **logiques** (CSS) de l'overlay.
#[derive(Debug, Clone, Copy, Deserialize)]
pub struct PickCorners {
    pub x0: i32,
    pub y0: i32,
    pub x1: i32,
    pub y1: i32,
}

/// Ouvre le sélecteur de **fenêtre** (jalon F).
pub fn show_window(app: &AppHandle) -> AppResult<()> {
    let monitor = monitor::under_cursor()?;
    place(app, &monitor, "Sélection de fenêtre")?;

    {
        let state = app.state::<PickerState>();
        *state.0.lock().expect(LOCK_ERR) = Some(Picker::Window(monitor));
    }

    reveal(app)
}

/// Ouvre le sélecteur de **zone** (jalon G).
pub fn show_region(app: &AppHandle) -> AppResult<()> {
    // 1. Geler l'écran **avant** d'afficher l'overlay : il n'y figure donc jamais.
    let (image, monitor) = capture::active_image()?;
    // 2. Écrire un PNG temporaire que la WebView affichera (`convertFileSrc`).
    let display = encode::save_temp_png(&image)?;
    // 3. Positionner/remplir l'overlay, puis armer l'état.
    place(app, &monitor, "Sélection de zone")?;
    {
        let state = app.state::<PickerState>();
        *state.0.lock().expect(LOCK_ERR) = Some(Picker::Region {
            monitor,
            image,
            display,
        });
    }

    reveal(app)
}

/// Ferme l'overlay (les deux modes).
pub fn hide(app: &AppHandle) -> AppResult<()> {
    {
        let state = app.state::<PickerState>();
        *state.0.lock().expect(LOCK_ERR) = None;
    }
    if let Some(window) = app.get_webview_window("overlay") {
        window
            .hide()
            .map_err(|e| AppError::Message(format!("overlay hide : {e}")))?;
    }
    Ok(())
}

/// Fenêtre sous le curseur, en coordonnées **locales logiques** de l'overlay.
///
/// `None` quand l'overlay n'est pas en mode fenêtre, ou qu'aucune fenêtre n'est
/// sélectionnable (bureau, barre des tâches…).
pub fn target(app: &AppHandle) -> AppResult<Option<WindowInfo>> {
    let monitor = {
        // `state` doit vivre dans une locale : le `MutexGuard` emprunte le `State`.
        let state = app.state::<PickerState>();
        let guard = state.0.lock().expect(LOCK_ERR);
        match guard.as_ref() {
            Some(Picker::Window(m)) => Some(m.clone()),
            _ => None,
        }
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

/// Informations du sélecteur de **zone**, ou `None` hors mode zone.
pub fn region_info(app: &AppHandle) -> AppResult<Option<RegionInfo>> {
    let state = app.state::<PickerState>();
    let guard = state.0.lock().expect(LOCK_ERR);

    Ok(match guard.as_ref() {
        Some(Picker::Region {
            monitor,
            image,
            display,
        }) => Some(RegionInfo {
            path: display.to_string_lossy().into_owned(),
            width: image.width,
            height: image.height,
            scale: monitor.scale,
        }),
        _ => None,
    })
}

/// Valide la sélection de zone : recadre l'écran gelé et déroule le flux commun
/// (copie auto → aperçu).
///
/// Une sélection trop petite (< `region::MIN_SIDE`) n'est **pas** une erreur :
/// on ne consomme rien, l'overlay reste ouvert et l'utilisateur réessaie.
pub fn confirm_region(app: &AppHandle, corners: PickCorners) -> AppResult<()> {
    let (monitor, image, rect) = {
        let state = app.state::<PickerState>();
        let mut guard = state.0.lock().expect(LOCK_ERR);

        let (scale, width, height) = match guard.as_ref() {
            Some(Picker::Region { monitor, image, .. }) => {
                (monitor.scale, image.width, image.height)
            }
            _ => return Err(AppError::Message("Aucune sélection de zone en cours.".into())),
        };

        match region::normalize_rect(
            corners.x0,
            corners.y0,
            corners.x1,
            corners.y1,
            scale,
            width,
            height,
        ) {
            Some(rect) => {
                // Sélection valide : on consomme l'état (l'image par `take`).
                let Some(Picker::Region { monitor, image, .. }) = guard.take() else {
                    return Err(AppError::Message("Sélection de zone perdue.".into()));
                };
                (monitor, image, rect)
            }
            // Trop petit : on ne consomme rien, l'overlay reste ouvert.
            None => return Ok(()),
        }
    };

    // L'overlay n'a plus besoin d'être affiché (l'image est déjà en mémoire).
    hide(app)?;

    let cropped = region::crop(&image, rect);

    if let Err(e) = crate::clipboard::copy_image(&cropped) {
        eprintln!("Copie automatique impossible : {e}");
    }

    let result = crate::commands::write_temp_png(&cropped)?;
    crate::preview::show(app, &result, &monitor)?;
    Ok(())
}

/// Positionne et dimensionne l'overlay sur `monitor`, et fixe son titre.
fn place(app: &AppHandle, monitor: &MonitorInfo, title: &str) -> AppResult<()> {
    let window = app
        .get_webview_window("overlay")
        .ok_or_else(|| AppError::Message("Fenêtre « overlay » introuvable.".into()))?;

    window
        .set_title(title)
        .map_err(|e| AppError::Message(format!("overlay titre : {e}")))?;
    window
        .set_position(PhysicalPosition::new(monitor.x, monitor.y))
        .map_err(|e| AppError::Message(format!("overlay position : {e}")))?;
    window
        .set_size(PhysicalSize::new(
            monitor.width.max(1) as u32,
            monitor.height.max(1) as u32,
        ))
        .map_err(|e| AppError::Message(format!("overlay taille : {e}")))?;
    Ok(())
}

/// Affiche l'overlay, lui donne le focus (pour capter le clavier) et **prévient
/// le front** qu'il doit relire son mode (fenêtre ou zone).
fn reveal(app: &AppHandle) -> AppResult<()> {
    let window = app
        .get_webview_window("overlay")
        .ok_or_else(|| AppError::Message("Fenêtre « overlay » introuvable.".into()))?;
    window
        .show()
        .map_err(|e| AppError::Message(format!("overlay show : {e}")))?;
    window
        .set_focus()
        .map_err(|e| AppError::Message(format!("overlay focus : {e}")))?;
    // La fenêtre est préchargée : sans cet événement, le composant figerait le
    // mode lu à son montage (au démarrage) au lieu du mode courant.
    let _ = app.emit(crate::events::OVERLAY_OPENED, ());
    Ok(())
}
