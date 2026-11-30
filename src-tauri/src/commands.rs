//! Couche mince : un point d'entrée par commande exposée au frontend.
//!
//! Aucune logique métier ici : on délègue aux modules dédiés (`capture`,
//! `storage`, `settings`…). Cela garde la logique testable hors WebView.

use serde::Serialize;

use crate::capture::monitor::{self, MonitorInfo};
use crate::capture::screen::GdiCapturer;
use crate::capture::{encode, CaptureRegion, Capturer};
use crate::error::{AppError, AppResult};

/// Résultat d'une capture renvoyé au frontend.
#[derive(Debug, Serialize)]
pub struct CaptureResult {
    /// Chemin absolu du fichier PNG écrit sur le disque.
    pub path: String,
    pub width: i32,
    pub height: i32,
}

/// Vérifie que la liaison front ↔ back est opérationnelle.
#[tauri::command]
pub fn ping() -> String {
    "pong".to_string()
}

/// Liste les moniteurs connectés.
#[tauri::command]
pub fn list_monitors() -> AppResult<Vec<MonitorInfo>> {
    monitor::list()
}

/// Renvoie le moniteur actuellement sous le curseur de la souris.
#[tauri::command]
pub fn monitor_under_cursor() -> AppResult<MonitorInfo> {
    monitor::under_cursor()
}

/// Capture le moniteur principal et enregistre le résultat dans un PNG
/// temporaire, dont on renvoie le chemin et les dimensions.
///
/// Étape C2 (capture GDI) + C3 (encodage PNG) réunies. Le fichier est placé
/// dans le dossier temporaire système (autorisé par `assetProtocol.scope`),
/// ce qui permet au front de l'afficher via `convertFileSrc`.
#[tauri::command]
pub fn capture_primary_screen() -> AppResult<CaptureResult> {
    let image = capture_primary_image()?;

    // Nom unique (horodatage en nanosecondes) : évite que la WebView ne
    // réaffiche une image mise en cache sous le même chemin.
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let path = std::env::temp_dir().join(format!("screencapt-{stamp}.png"));

    encode::save_png(&image, &path)?;

    Ok(CaptureResult {
        path: path.to_string_lossy().into_owned(),
        width: image.width,
        height: image.height,
    })
}

/// Capture le moniteur principal ET copie l'image dans le presse-papier.
/// Réutilisé par la commande front ET par le menu du tray.
pub fn capture_primary_and_copy() -> AppResult<(i32, i32)> {
    let image = capture_primary_image()?;
    let (w, h) = (image.width, image.height);
    crate::clipboard::copy_image(&image)?;
    Ok((w, h))
}

/// Commande front : capture le moniteur principal et **copie l'image dans le
/// presse-papier** (C5). Renvoie les dimensions de la capture pour confirmation
/// côté front. Délègue à `capture_primary_and_copy` (partagée avec le tray).
#[tauri::command]
pub fn copy_primary_screen() -> AppResult<(i32, i32)> {
    capture_primary_and_copy()
}

/// Capture le moniteur principal (C2) et renvoie les pixels en mémoire.
///
/// Logique partagée par les commandes de capture : on isole ici la sélection du
/// moniteur et l'appel au moteur GDI.
fn capture_primary_image() -> AppResult<crate::capture::CaptureImage> {
    // Récupère le moniteur principal dans la liste (repli : le premier).
    let monitors = monitor::list()?;
    let target = monitors
        .iter()
        .find(|m| m.is_primary)
        .or_else(|| monitors.first())
        .ok_or_else(|| AppError::Message("Aucun moniteur détecté.".into()))?;

    let region = CaptureRegion {
        x: target.x,
        y: target.y,
        width: target.width,
        height: target.height,
    };

    GdiCapturer.capture_region(region)
}

/// Renvoie les réglages persistés (ou les valeurs par défaut au 1er lancement).
#[tauri::command]
pub fn get_settings(app: tauri::AppHandle) -> AppResult<crate::settings::Settings> {
    crate::settings::load(&app)
}

/// Persiste les réglages fournis par le frontend.
#[tauri::command]
pub fn set_settings(
    app: tauri::AppHandle,
    settings: crate::settings::Settings,
) -> AppResult<()> {
    crate::settings::save(&app, &settings)
}
