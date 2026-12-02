//! Icône et menu de la barre système (jalon B2).
//!
//! Le menu offre l'accès rapide aux modes de capture (les modes fenêtre et zone
//! seront activés aux jalons F et G), à la fenêtre principale et à la sortie.

use tauri::{
    menu::{Menu, MenuItem, PredefinedMenuItem},
    tray::TrayIconBuilder,
    App, AppHandle, Emitter, Manager,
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
        ID_OPEN => focus_main(app),
        // « Préférences » ouvre la fenêtre principale ET bascule l'onglet :
        // `focus_main` l'affiche, puis l'événement fait naviguer le front.
        ID_SETTINGS => {
            focus_main(app);
            if let Err(e) = app.emit_to("main", crate::events::SHOW_PREFERENCES, ()) {
                eprintln!("Navigation vers les préférences impossible : {e}");
            }
        }
        ID_SCREEN => run_mode(app, crate::modes::SCREEN),
        ID_WINDOW => run_mode(app, crate::modes::WINDOW),
        ID_REGION => run_mode(app, crate::modes::REGION),
        ID_QUIT => app.exit(0),
        _ => {}
    }
}

/// Déclenche un mode de capture, en journalisant un éventuel échec.
fn run_mode(app: &AppHandle, mode: &str) {
    if let Err(e) = crate::modes::trigger(app, mode) {
        eprintln!("Capture « {mode} » depuis le tray impossible : {e}");
    }
}

/// Ramène la fenêtre principale au premier plan.
///
/// La fenêtre peut être **cachée** (fermeture par la croix interceptée dans
/// `lib.rs`) ou **réduite**. `unminimize` puis `show` la rendent visible ;
/// `set_focus` la met au premier plan.
fn focus_main(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
}
