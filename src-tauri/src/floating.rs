//! Barre flottante des modes (pill horizontale haut-centrée).
//!
//! Deux responsabilités **séparées**, comme `preview.rs` :
//! - [`placement`] : géométrie **pure** (coin haut-gauche pour un moniteur) ;
//! - [`show`] / [`hide`] / [`toggle`] : effets système (position, protection
//!   capture, focus).

use tauri::{AppHandle, Manager, PhysicalPosition};

use crate::capture::monitor;
use crate::error::{AppError, AppResult};

/// Label de la fenêtre Tauri (doit correspondre à `tauri.conf.json`).
pub const LABEL: &str = "floating-bar";

/// Marge (px) voulue entre le haut du moniteur et le haut de la **pilule**.
const BAR_MARGIN: i32 = 24;

/// Marge transparente (px) au-dessus de la pilule, réservée à l'ombre portée.
///
/// **Doit rester synchronisée** avec `pt-6` (24 px) de
/// `src/windows/FloatingBarWindow.tsx` : la fenêtre a grandi pour laisser
/// respirer l'ombre (`glass-pill`, blur 40 px) ; la pilule y est épinglée en
/// haut, d'où cette marge.
const TOP_PAD: i32 = 24;

/// Marge (px) entre le haut du moniteur et le haut de la **fenêtre**.
///
/// La fenêtre réserve `TOP_PAD` px transparents au-dessus de la pilule : on la
/// remonte d'autant pour que la pilule reste à `BAR_MARGIN` px du bord.
const TOP_MARGIN: i32 = BAR_MARGIN - TOP_PAD;

/// Coin haut-gauche de la **fenêtre**, en **pixels physiques**.
///
/// Centrage horizontal sur le moniteur ; `y` place la fenêtre de sorte que la
/// pilule (décalée de `TOP_PAD` px dans le front) reste à `BAR_MARGIN` px du
/// haut du moniteur. La fonction est **pure** (testable sans WebView) ; `x` est
/// borné pour rester dans le moniteur si la barre dépassait un jour la largeur
/// de l'écran : quand `max_x < min_x` (barre plus large que l'écran), la borne
/// haute est repliée sur le bord gauche. `min_x.max(max_x)` garantit
/// `lo <= hi`, sinon `clamp` panique.
pub fn placement(monitor_x: i32, monitor_y: i32, monitor_width: i32, bar_width: i32) -> (i32, i32) {
    let min_x = monitor_x;
    let max_x = monitor_x + monitor_width - bar_width;
    let x = monitor_x + (monitor_width - bar_width) / 2;
    (
        x.clamp(min_x, min_x.max(max_x)),
        monitor_y + TOP_MARGIN,
    )
}

/// Affiche la barre, centrée sur le **moniteur du curseur**, et lui donne le
/// focus (pour capter `Échap`).
pub fn show(app: &AppHandle) -> AppResult<()> {
    let window = app
        .get_webview_window(LABEL)
        .ok_or_else(|| AppError::Message(format!("Fenêtre « {LABEL} » introuvable.")))?;

    let monitor = monitor::under_cursor()?;

    // Taille **physique** effective (les tailles déclarées sont logiques).
    let size = window
        .outer_size()
        .map_err(|e| AppError::Message(format!("outer_size : {e}")))?;

    let (x, y) = placement(monitor.x, monitor.y, monitor.width, size.width as i32);

    window
        .set_position(PhysicalPosition::new(x, y))
        .map_err(|e| AppError::Message(format!("set_position : {e}")))?;

    // La barre ne doit jamais apparaître dans une capture d'écran.
    let _ = window.set_content_protected(true);

    window
        .show()
        .map_err(|e| AppError::Message(format!("show {LABEL} : {e}")))?;
    window
        .set_focus()
        .map_err(|e| AppError::Message(format!("set_focus {LABEL} : {e}")))?;
    Ok(())
}

/// Masque la barre (Fermer, `Échap`, choix d'un mode, re-raccourci).
pub fn hide(app: &AppHandle) -> AppResult<()> {
    if let Some(window) = app.get_webview_window(LABEL) {
        window
            .hide()
            .map_err(|e| AppError::Message(format!("hide {LABEL} : {e}")))?;
    }
    Ok(())
}

/// Bascule : masque si la barre est visible, affiche sinon.
pub fn toggle(app: &AppHandle) -> AppResult<()> {
    let visible = app
        .get_webview_window(LABEL)
        .and_then(|w| w.is_visible().ok())
        .unwrap_or(false);

    if visible {
        hide(app)
    } else {
        show(app)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn centers_horizontally_on_a_1080p_monitor() {
        // 1920 × 1080, fenêtre de 360 px → (1920 - 360) / 2 = 780.
        assert_eq!(placement(0, 0, 1920, 360), (780, 0));
    }

    #[test]
    fn respects_the_offset_of_a_secondary_monitor() {
        // Moniteur secondaire décalé : x = 1920, largeur 1280.
        // 1920 + (1280 - 360) / 2 = 1920 + 460 = 2380.
        assert_eq!(placement(1920, 0, 1280, 360), (2380, 0));
    }

    #[test]
    fn clamps_a_bar_wider_than_the_monitor() {
        // Barre plus large que l'écran : bornée à gauche du moniteur.
        assert_eq!(placement(0, 0, 200, 360), (0, 0));
    }

    #[test]
    fn keeps_the_pill_at_the_top_margin() {
        // Invariant : la fenêtre est remontée de la marge transparente (`TOP_PAD`)
        // du front, donc la pilule reste à `BAR_MARGIN` px du haut du moniteur.
        assert_eq!(placement(0, 0, 1920, 360).1 + TOP_PAD, BAR_MARGIN);
    }
}
