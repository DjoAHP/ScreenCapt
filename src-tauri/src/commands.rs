//! Couche mince : un point d'entrée par commande exposée au frontend.
//!
//! Aucune logique métier ici : on délègue aux modules dédiés (`capture`,
//! `storage`, `settings`…). Cela garde la logique testable hors WebView.

use serde::Serialize;
use tauri::Manager;

use crate::capture::monitor::{self, MonitorInfo};
use crate::capture::{self, encode, CaptureImage};
use crate::error::{AppError, AppResult};

/// Résultat d'une capture renvoyé au frontend.
#[derive(Debug, Clone, Serialize)]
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

/// Écrit `image` dans un PNG **temporaire horodaté** et renvoie son chemin.
///
/// Le nom unique (nanosecondes) évite que la WebView ne réaffiche une image
/// mise en cache sous le même chemin.
fn write_temp_png(image: &CaptureImage) -> AppResult<CaptureResult> {
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let path = std::env::temp_dir().join(format!("screencapt-{stamp}.png"));
    encode::save_png(image, &path)?;

    Ok(CaptureResult {
        path: path.to_string_lossy().into_owned(),
        width: image.width,
        height: image.height,
    })
}

/// Capture le moniteur actif, **copie** l'image, puis affiche l'aperçu.
/// Partagé par la commande front, le tray et le raccourci global (D4).
pub fn capture_screen_and_show(app: &tauri::AppHandle) -> AppResult<CaptureResult> {
    let (image, monitor) = capture::active_image()?;

    // Copie automatique. Une copie impossible (presse-papier occupé) n'empêche
    // pas l'aperçu : on journalise et on poursuit.
    if let Err(e) = crate::clipboard::copy_image(&image) {
        eprintln!("Copie automatique impossible : {e}");
    }

    let result = write_temp_png(&image)?;
    crate::preview::show(app, &result, &monitor)?;
    Ok(result)
}

/// Commande front : capture le moniteur actif et affiche l'aperçu flottant.
#[tauri::command]
pub fn capture_screen(app: tauri::AppHandle) -> AppResult<CaptureResult> {
    capture_screen_and_show(&app)
}

/// Cache la fenêtre d'aperçu (bouton Fermer, touche Échap, ou délai écoulé).
#[tauri::command]
pub fn hide_preview(app: tauri::AppHandle) -> AppResult<()> {
    if let Some(window) = app.get_webview_window("preview") {
        window
            .hide()
            .map_err(|e| AppError::Message(format!("hide preview : {e}")))?;
    }
    Ok(())
}

/// Capture le moniteur actif ET copie l'image dans le presse-papier.
/// Réutilisé par la commande front ET par le menu du tray.
pub fn capture_active_and_copy() -> AppResult<(i32, i32)> {
    let (image, _monitor) = capture::active_image()?;
    let (w, h) = (image.width, image.height);
    crate::clipboard::copy_image(&image)?;
    Ok((w, h))
}

/// Commande front : capture le moniteur actif et copie dans le presse-papier.
#[tauri::command]
pub fn copy_screen() -> AppResult<(i32, i32)> {
    capture_active_and_copy()
}

/// Renvoie les réglages persistés (ou les valeurs par défaut au 1er lancement).
#[tauri::command]
pub fn get_settings(app: tauri::AppHandle) -> AppResult<crate::settings::Settings> {
    crate::settings::load(&app)
}

/// Persiste les réglages, puis **applique** ce qui doit l'être tout de suite :
/// le dossier pour le protocole `asset://` et le raccourci de capture d'écran.
#[tauri::command]
pub fn set_settings(
    app: tauri::AppHandle,
    settings: crate::settings::Settings,
) -> AppResult<()> {
    crate::settings::save(&app, &settings)?;

    // Les vignettes de l'Accueil sont chargées via `convertFileSrc`, donc
    // `asset://`. Le scope statique de `tauri.conf.json` ne couvre que
    // `$PICTURE`/`$TEMP` : un dossier personnalisé doit être autorisé ici.
    app.asset_protocol_scope()
        .allow_directory(&settings.save_dir, true)
        .map_err(|e| AppError::Message(format!("Dossier non autorisé : {e}")))?;

    // Applique le raccourci à chaud (pas besoin de relancer l'application).
    crate::hotkeys::apply(&app, &settings.hotkeys.screen);

    Ok(())
}

/// Enregistre la capture `path` dans le dossier configuré et renvoie le chemin
/// final.
///
/// Le PNG temporaire produit par la capture est **relu puis réencodé** au format
/// choisi dans les réglages (`settings.format`). On perd un aller-retour disque
/// mais on évite de maintenir un cache d'images en mémoire.
#[tauri::command]
pub fn save_capture(app: tauri::AppHandle, path: String) -> AppResult<String> {
    let settings = crate::settings::load(&app)?;

    let dir = std::path::PathBuf::from(&settings.save_dir);
    std::fs::create_dir_all(&dir)?;

    let image = image::open(&path)
        .map_err(|e| AppError::Message(format!("Lecture de la capture impossible : {e}")))?;

    let name = crate::storage::naming::file_name(
        &crate::storage::naming::timestamp(),
        crate::storage::extension(settings.format),
    );
    let dest = dir.join(name);

    crate::storage::encode(&image, &dest, settings.format)?;
    Ok(dest.to_string_lossy().into_owned())
}

/// Liste les captures récentes du dossier configuré (Accueil, jalon E2).
#[tauri::command]
pub fn list_recent_captures(
    app: tauri::AppHandle,
    limit: usize,
) -> AppResult<Vec<crate::storage::recent::CaptureFile>> {
    let settings = crate::settings::load(&app)?;
    crate::storage::recent::list(std::path::Path::new(&settings.save_dir), limit)
}
