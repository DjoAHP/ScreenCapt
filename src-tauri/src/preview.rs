//! Fenêtre d'aperçu flottant (jalon D).
//!
//! Deux responsabilités :
//! - calculer la **position** de l'aperçu (géométrie pure, testable) ;
//! - **afficher** la fenêtre `preview` en lui transmettant l'image via
//!   l'événement `capture-completed`.

use tauri::{AppHandle, Emitter, Manager, PhysicalPosition};

use crate::capture::monitor::MonitorInfo;
use crate::commands::CaptureResult;
use crate::error::{AppError, AppResult};
use crate::events::CAPTURE_COMPLETED;

/// Marge (px) entre la capture / les bords du moniteur et l'aperçu.
const MARGIN: i32 = 12;

/// Rectangle en **pixels physiques**.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

/// Calcule le coin haut-gauche de la fenêtre d'aperçu.
///
/// Règle : placement idéal **juste sous** la zone capturée ; si cela dépasse le
/// bas du moniteur, l'aperçu est remonté **à l'intérieur** (bas de la zone
/// capturée). La position est ensuite **bornée** dans le moniteur, marges
/// comprises.
pub fn placement(
    capture: Rect,
    monitor: Rect,
    window_width: i32,
    window_height: i32,
) -> (i32, i32) {
    let min_x = monitor.x + MARGIN;
    let max_x = monitor.x + monitor.width - window_width - MARGIN;
    let min_y = monitor.y + MARGIN;
    let max_y = monitor.y + monitor.height - window_height - MARGIN;

    // Sous la zone capturée, sinon repli à l'intérieur (bas de la capture).
    let mut y = capture.y + capture.height + MARGIN;
    if y > max_y {
        y = capture.y + capture.height - window_height - MARGIN;
    }

    let x = capture.x;

    // Bornage final. `min().max()` garantit `lo <= hi` (sinon `clamp` panique
    // quand la fenêtre est plus grande que le moniteur).
    (
        x.clamp(min_x.min(max_x), max_x.max(min_x)),
        y.clamp(min_y.min(max_y), max_y.max(min_y)),
    )
}

/// Affiche l'aperçu pour un résultat de capture donné.
///
/// Précondition : la fenêtre `preview` est déclarée dans `tauri.conf.json` et
/// donc créée (cachée) au démarrage → son écouteur `capture-completed` est déjà
/// branché quand cet événement est émis.
pub fn show(app: &AppHandle, result: &CaptureResult, monitor: &MonitorInfo) -> AppResult<()> {
    let window = app
        .get_webview_window("preview")
        .ok_or_else(|| AppError::Message("Fenêtre « preview » introuvable.".into()))?;

    // Taille **physique** effective : les tailles déclarées sont logiques, il
    // faut la taille réelle pour un placement juste en DPI mixte.
    let size = window
        .outer_size()
        .map_err(|e| AppError::Message(format!("outer_size : {e}")))?;

    let rect = Rect {
        x: monitor.x,
        y: monitor.y,
        width: monitor.width,
        height: monitor.height,
    };

    // Capture pleine écran : la zone capturée == le moniteur.
    let (x, y) = placement(rect, rect, size.width as i32, size.height as i32);

    window
        .set_position(PhysicalPosition::new(x, y))
        .map_err(|e| AppError::Message(format!("set_position : {e}")))?;

    // L'aperçu ne doit jamais apparaître dans une future capture d'écran.
    let _ = window.set_content_protected(true);

    // Prévenir le front (l'image est prête) AVANT d'afficher.
    app.emit_to("preview", CAPTURE_COMPLETED, result.clone())
        .map_err(|e| AppError::Message(format!("emit preview : {e}")))?;

    window
        .show()
        .map_err(|e| AppError::Message(format!("show preview : {e}")))?;
    window
        .set_focus()
        .map_err(|e| AppError::Message(format!("set_focus preview : {e}")))?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn monitor_1080p() -> Rect {
        Rect { x: 0, y: 0, width: 1920, height: 1080 }
    }

    #[test]
    fn places_below_a_small_capture() {
        let cap = Rect { x: 100, y: 100, width: 400, height: 300 };
        assert_eq!(placement(cap, monitor_1080p(), 380, 320), (100, 412));
    }

    #[test]
    fn falls_back_inside_for_a_full_screen_capture() {
        let cap = Rect { x: 0, y: 0, width: 1920, height: 1080 };
        let (x, y) = placement(cap, monitor_1080p(), 380, 320);
        assert_eq!(x, 12);
        assert_eq!(y, 1080 - 320 - 12);
    }

    #[test]
    fn clamps_to_the_left_and_right_edges() {
        let left = Rect { x: 0, y: 100, width: 50, height: 50 };
        let right = Rect { x: 1900, y: 100, width: 20, height: 20 };
        assert_eq!(placement(left, monitor_1080p(), 380, 320).0, 12);
        assert_eq!(placement(right, monitor_1080p(), 380, 320).0, 1920 - 380 - 12);
    }

    #[test]
    fn works_on_a_secondary_monitor_offset() {
        let mon2 = Rect { x: 1920, y: 0, width: 1280, height: 720 };
        let cap = Rect { x: 1920, y: 0, width: 1280, height: 720 };
        let (x, y) = placement(cap, mon2, 380, 320);
        assert_eq!(x, 1920 + 12);
        assert_eq!(y, 720 - 320 - 12);
    }
}
