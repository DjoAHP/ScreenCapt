//! Fenêtre d'édition des annotations (SP2a).
//!
//! Deux responsabilités, comme `preview.rs` :
//! - **ouvrir/fermer** la fenêtre `editor` (effets système, ajoutés à la Task 2) ;
//! - convertir le **PNG aplati** produit par le canvas en `CaptureImage` /
//!   `DynamicImage` (helpers purs, testables sans WebView).

use image::DynamicImage;
use tauri::{AppHandle, Emitter, Manager};

use crate::capture::CaptureImage;
use crate::error::{AppError, AppResult};
use crate::events::EDITOR_OPENED;

/// Convertit des pixels **RGBA** en `CaptureImage` (pixels **BGRA**), format
/// attendu par le presse-papier (`clipboard::copy_image` écrit les octets tels
/// quels dans un DIB 32 bits). L'alpha est forcé opaque : le DIB l'ignore.
pub fn rgba_to_capture_image(width: i32, height: i32, rgba: &[u8]) -> CaptureImage {
    let mut pixels = Vec::with_capacity(rgba.len());
    for px in rgba.as_chunks::<4>().0 {
        pixels.push(px[2]); // Bleu (le RGBA source est Rouge, Vert, Bleu)
        pixels.push(px[1]); // Vert
        pixels.push(px[0]); // Rouge
        pixels.push(255); // Alpha opaque
    }
    CaptureImage { width, height, pixels }
}

/// Décode un PNG en mémoire → `CaptureImage` prêt pour le presse-papier.
pub fn decode_png_to_capture(png: &[u8]) -> AppResult<CaptureImage> {
    let image = decode_png(png)?;
    let rgba = image.to_rgba8();
    Ok(rgba_to_capture_image(
        rgba.width() as i32,
        rgba.height() as i32,
        rgba.as_raw(),
    ))
}

/// Décode un PNG en mémoire → `DynamicImage` (pour l'enregistrement).
pub fn decode_png(png: &[u8]) -> AppResult<DynamicImage> {
    image::load_from_memory(png).map_err(|e| AppError::Message(format!("PNG illisible : {e}")))
}

/// Label de la fenêtre Tauri (doit correspondre à `tauri.conf.json`).
pub const LABEL: &str = "editor";

/// Ouvre l'éditeur sur l'image `path`.
///
/// Précondition : la fenêtre `editor` est déclarée dans `tauri.conf.json` et
/// donc créée (cachée) au démarrage → son écouteur `editor-opened` est déjà
/// branché quand l'événement est émis.
pub fn open(app: &AppHandle, path: &str) -> AppResult<()> {
    // L'aperçu laisse la place à l'éditeur.
    if let Some(preview) = app.get_webview_window("preview") {
        let _ = preview.hide();
    }

    let window = app
        .get_webview_window(LABEL)
        .ok_or_else(|| AppError::Message(format!("Fenêtre « {LABEL} » introuvable.")))?;

    // Prévenir le front (l'image est prête) AVANT d'afficher.
    app.emit_to(LABEL, EDITOR_OPENED, path.to_string())
        .map_err(|e| AppError::Message(format!("emit {LABEL} : {e}")))?;

    window
        .show()
        .map_err(|e| AppError::Message(format!("show {LABEL} : {e}")))?;
    window
        .set_focus()
        .map_err(|e| AppError::Message(format!("set_focus {LABEL} : {e}")))?;
    Ok(())
}

/// Masque l'éditeur.
pub fn hide(app: &AppHandle) -> AppResult<()> {
    if let Some(window) = app.get_webview_window(LABEL) {
        window
            .hide()
            .map_err(|e| AppError::Message(format!("hide {LABEL} : {e}")))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{codecs::png::PngEncoder, ExtendedColorType, ImageEncoder};

    /// Encode un PNG 1×1 (couleur donnée) en mémoire.
    fn png_1x1(r: u8, g: u8, b: u8, a: u8) -> Vec<u8> {
        let src = image::RgbaImage::from_pixel(1, 1, image::Rgba([r, g, b, a]));
        let mut out = Vec::new();
        PngEncoder::new(&mut out)
            .write_image(src.as_raw(), 1, 1, ExtendedColorType::Rgba8)
            .unwrap();
        out
    }

    #[test]
    fn rgba_is_swapped_to_bgra_and_alpha_is_forced_opaque() {
        // 2 pixels : rouge pur, bleu pur. L'alpha d'entrée est ignoré.
        let rgba = [255, 0, 0, 10, 0, 0, 255, 20];
        let img = rgba_to_capture_image(2, 1, &rgba);
        assert_eq!((img.width, img.height), (2, 1));
        assert_eq!(img.pixels, vec![0, 0, 255, 255, 255, 0, 0, 255]);
    }

    #[test]
    fn decode_png_to_capture_keeps_size_and_swaps_channels() {
        let img = decode_png_to_capture(&png_1x1(255, 0, 0, 255)).unwrap();
        assert_eq!((img.width, img.height), (1, 1));
        assert_eq!(img.pixels, vec![0, 0, 255, 255]); // BGRA
    }

    #[test]
    fn invalid_bytes_are_reported_as_an_error() {
        assert!(decode_png_to_capture(&[0, 1, 2, 3]).is_err());
    }
}
