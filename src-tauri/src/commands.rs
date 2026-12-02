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
pub(crate) fn write_temp_png(image: &CaptureImage) -> AppResult<CaptureResult> {
    let path = encode::save_temp_png(image)?;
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

/// Masque la barre flottante (bouton Fermer, touche `Échap`).
#[tauri::command]
pub fn hide_floating_bar(app: tauri::AppHandle) -> AppResult<()> {
    crate::floating::hide(&app)
}

/// Déclenche un mode depuis la barre flottante : **masque d'abord** la barre,
/// puis lance le flux (écran / fenêtre / zone).
///
/// Masquer avant est essentiel : la barre ne doit ni obstruer l'overlay ni
/// apparaître dans la capture. Un échec du déclenchement est journalisé sans
/// bloquer (l'erreur ne remonte pas au front).
#[tauri::command]
pub fn floating_bar_run(app: tauri::AppHandle, mode: String) -> AppResult<()> {
    crate::floating::hide(&app)?;

    if let Err(e) = crate::modes::trigger(&app, &mode) {
        eprintln!("Mode « {mode} » depuis la barre impossible : {e}");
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

    // Applique les raccourcis à chaud (pas besoin de relancer l'application).
    crate::hotkeys::apply(&app, crate::modes::SCREEN, &settings.hotkeys.screen);
    crate::hotkeys::apply(&app, crate::modes::WINDOW, &settings.hotkeys.window);
    crate::hotkeys::apply(&app, crate::modes::REGION, &settings.hotkeys.region);
    crate::hotkeys::apply(
        &app,
        crate::hotkeys::MODE_FLOATING_BAR,
        &settings.hotkeys.floating_bar,
    );

    // Inscrit ou retire l'application des programmes de démarrage Windows.
    // Idempotent : applique l'état voulu par les réglages.
    crate::autostart::apply(&app, settings.autostart)?;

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

/// Capture la fenêtre sous le curseur et affiche l'aperçu (jalon F).
///
/// Partagé par le clic de l'overlay, le raccourci et le tray (F4).
pub fn capture_window_and_show(app: &tauri::AppHandle) -> AppResult<CaptureResult> {
    // Ferme l'overlay AVANT de capturer : rien de ScreenCapt à l'écran.
    crate::overlay::hide(app).ok();

    let (image, info) = capture::window::capture_under_cursor()?;

    // Copie automatique (comme la capture d'écran).
    if let Err(e) = crate::clipboard::copy_image(&image) {
        eprintln!("Copie automatique impossible : {e}");
    }

    let result = write_temp_png(&image)?;

    // Le curseur est resté sur la fenêtre : son moniteur sert à placer l'aperçu.
    let monitor = monitor::under_cursor()?;
    crate::preview::show(app, &result, &monitor)?;

    eprintln!("Capture de fenêtre : « {} »", info.title);

    Ok(result)
}

/// Confirme la sélection : capture la fenêtre sous le curseur.
#[tauri::command]
pub fn confirm_window_pick(app: tauri::AppHandle) -> AppResult<()> {
    capture_window_and_show(&app).map(|_| ())
}

/// Ouvre le sélecteur de fenêtre (carte « Fenêtre », raccourci, tray — jalon F).
#[tauri::command]
pub fn pick_window(app: tauri::AppHandle) -> AppResult<()> {
    crate::overlay::show_window(&app)
}

/// Fenêtre actuellement sous le curseur, en coordonnées locales de l'overlay.
#[tauri::command]
pub fn window_target(
    app: tauri::AppHandle,
) -> AppResult<Option<crate::capture::window::WindowInfo>> {
    crate::overlay::target(&app)
}

/// Annule la sélection en cours (Échap ou clic droit), quel que soit le mode.
#[tauri::command]
pub fn cancel_pick(app: tauri::AppHandle) -> AppResult<()> {
    crate::overlay::hide(&app)
}

/// Ouvre le sélecteur de zone (carte « Zone », raccourci, tray — jalon G).
#[tauri::command]
pub fn pick_region(app: tauri::AppHandle) -> AppResult<()> {
    crate::overlay::show_region(&app)
}

/// Infos de l'écran gelé pour l'overlay, ou `null` hors mode zone.
#[tauri::command]
pub fn region_info(
    app: tauri::AppHandle,
) -> AppResult<Option<crate::overlay::RegionInfo>> {
    crate::overlay::region_info(&app)
}

/// Valide la sélection de zone (coins logiques) : recadre et affiche l'aperçu.
#[tauri::command]
pub fn confirm_region(
    app: tauri::AppHandle,
    corners: crate::overlay::PickCorners,
) -> AppResult<()> {
    crate::overlay::confirm_region(&app, corners)
}

/// Ouvre l'éditeur d'annotation sur l'image `path` (SP2a).
#[tauri::command]
pub fn open_editor(app: tauri::AppHandle, path: String) -> AppResult<()> {
    crate::editor::open(&app, &path)
}

/// Masque l'éditeur d'annotation.
#[tauri::command]
pub fn hide_editor(app: tauri::AppHandle) -> AppResult<()> {
    crate::editor::hide(&app)
}

/// Copie l'image annotée (PNG aplati, **corps binaire**) dans le presse-papier.
///
/// Le front appelle `invoke("copy_edited_image", pngBytes)` : le corps de la
/// requête est brut (`InvokeBody::Raw`), pas un objet JSON.
#[tauri::command]
pub fn copy_edited_image(request: tauri::ipc::Request) -> AppResult<()> {
    let tauri::ipc::InvokeBody::Raw(png) = request.body() else {
        return Err(AppError::Message("Corps de requête binaire attendu.".into()));
    };
    let image = crate::editor::decode_png_to_capture(png)?;
    crate::clipboard::copy_image(&image)
}

/// Enregistre l'image annotée (PNG aplati, **corps binaire**) au format des
/// réglages ; renvoie le chemin final.
#[tauri::command]
pub fn save_edited_image(app: tauri::AppHandle, request: tauri::ipc::Request) -> AppResult<String> {
    let tauri::ipc::InvokeBody::Raw(png) = request.body() else {
        return Err(AppError::Message("Corps de requête binaire attendu.".into()));
    };
    let image = crate::editor::decode_png(png)?;

    let settings = crate::settings::load(&app)?;
    let dir = std::path::PathBuf::from(&settings.save_dir);
    std::fs::create_dir_all(&dir)?;

    let name = crate::storage::naming::file_name(
        &crate::storage::naming::timestamp(),
        crate::storage::extension(settings.format),
    );
    let dest = dir.join(name);
    crate::storage::encode(&image, &dest, settings.format)?;
    Ok(dest.to_string_lossy().into_owned())
}
