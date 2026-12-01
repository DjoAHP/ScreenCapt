//! Icône et menu de la barre système (jalon B2).
//!
//! Le menu offre l'accès rapide aux modes de capture (les modes fenêtre et zone
//! seront activés aux jalons F et G), à la fenêtre principale et à la sortie.

use tauri::{
    menu::{Menu, MenuItem, PredefinedMenuItem},
    tray::TrayIconBuilder,
    App, AppHandle, Manager,
};

/// Identifiants des entrées du menu (contrat interne stable).
pub const ID_OPEN: &str = "tray-open";
pub const ID_SCREEN: &str = "tray-screen";
pub const ID_WINDOW: &str = "tray-window";
pub const ID_REGION: &str = "tray-region";
pub const ID_SETTINGS: &str = "tray-settings";
pub const ID_QUIT: &str = "tray-quit";

/// Construit l'icône de la barre système et son menu déroulant.
pub fn init(app: &App) -> tauri::Result<()> {
    let open = MenuItem::with_id(app, ID_OPEN, "Ouvrir ScreenCapt", true, None::<&str>)?;
    let screen = MenuItem::with_id(app, ID_SCREEN, "Capturer l'écran", true, None::<&str>)?;
    // Jalons F et G : fenêtre et zone actives.
    let window = MenuItem::with_id(app, ID_WINDOW, "Capturer une fenêtre", true, None::<&str>)?;
    let region = MenuItem::with_id(app, ID_REGION, "Capturer une zone", true, None::<&str>)?;
    let settings = MenuItem::with_id(app, ID_SETTINGS, "Préférences", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, ID_QUIT, "Quitter", true, None::<&str>)?;
    let separator = PredefinedMenuItem::separator(app)?;

    let menu = Menu::with_items(
        app,
        &[&open, &screen, &window, &region, &separator, &settings, &quit],
    )?;

    TrayIconBuilder::new()
        .icon(
            app.default_window_icon()
                .expect("icône d'application absente")
                .clone(),
        )
        .tooltip("ScreenCapt")
        .menu(&menu)
        .on_menu_event(|app, event| handle_menu(app, event.id.as_ref()))
        .build(app)?;

    Ok(())
}

/// Répartit les clics du menu vers l'action correspondante.
fn handle_menu(app: &AppHandle, id: &str) {
    match id {
        ID_OPEN | ID_SETTINGS => focus_main(app),
        ID_SCREEN => {
            if let Err(e) = crate::commands::capture_screen_and_show(app) {
                eprintln!("Capture depuis le tray impossible : {e}");
            }
        }
        ID_WINDOW => {
            if let Err(e) = crate::overlay::show_window(app) {
                eprintln!("Ouverture du sélecteur depuis le tray impossible : {e}");
            }
        }
        ID_REGION => {
            if let Err(e) = crate::overlay::show_region(app) {
                eprintln!("Ouverture du sélecteur de zone depuis le tray impossible : {e}");
            }
        }
        ID_QUIT => app.exit(0),
        _ => {}
    }
}

/// Ramène la fenêtre principale au premier plan.
fn focus_main(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.set_focus();
    }
}
