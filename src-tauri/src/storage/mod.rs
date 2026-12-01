//! Enregistrement des captures sur le disque (jalon E1).
//!
//! Le module sépare deux responsabilités pour rester testable sans WebView :
//! - `naming` : fabriquer le nom de fichier (`naming.rs`) ;
//! - `recent` : relire les captures déjà enregistrées (ajouté en E2).
//!
//! `encode` convertit l'image en mémoire vers le format d'export choisi.

pub mod db;
pub mod naming;
pub mod recent;

use std::path::Path;

use image::codecs::jpeg::JpegEncoder;
use image::codecs::png::PngEncoder;
use image::codecs::webp::WebPEncoder;
use image::{DynamicImage, ExtendedColorType, ImageEncoder};

use crate::error::AppResult;
use crate::settings::ExportFormat;

/// Qualité JPEG (0-100) : 90 = bon compromis lisibilité / poids.
const JPEG_QUALITY: u8 = 90;

/// Extension de fichier associée à un format d'export.
///
/// On utilise `jpg` (et non `jpeg`) : c'est l'extension que Windows associe
/// aux visionneuses d'images par défaut.
pub fn extension(format: ExportFormat) -> &'static str {
    match format {
        ExportFormat::Png => "png",
        ExportFormat::Jpeg => "jpg",
        ExportFormat::Webp => "webp",
    }
}

/// Écrit `image` dans le fichier `dest`, au format demandé.
///
/// Les encodeurs sont explicites (plutôt que
/// `DynamicImage::save_with_format`) pour maîtriser la qualité JPEG, et parce
/// que JPEG n'accepte pas la couche alpha : on convertit donc explicitement
/// les pixels vers le bon type de couleur avant d'encoder.
pub fn encode(image: &DynamicImage, dest: &Path, format: ExportFormat) -> AppResult<()> {
    let writer = std::io::BufWriter::new(std::fs::File::create(dest)?);

    match format {
        ExportFormat::Png => {
            let pixels = image.to_rgba8();
            PngEncoder::new(writer).write_image(
                pixels.as_raw(),
                pixels.width(),
                pixels.height(),
                ExtendedColorType::Rgba8,
            )?;
        }
        ExportFormat::Jpeg => {
            let pixels = image.to_rgb8();
            JpegEncoder::new_with_quality(writer, JPEG_QUALITY).write_image(
                pixels.as_raw(),
                pixels.width(),
                pixels.height(),
                ExtendedColorType::Rgb8,
            )?;
        }
        ExportFormat::Webp => {
            let pixels = image.to_rgba8();
            WebPEncoder::new_lossless(writer).write_image(
                pixels.as_raw(),
                pixels.width(),
                pixels.height(),
                ExtendedColorType::Rgba8,
            )?;
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extensions_follow_the_windows_conventions() {
        assert_eq!(extension(ExportFormat::Png), "png");
        assert_eq!(extension(ExportFormat::Jpeg), "jpg");
        assert_eq!(extension(ExportFormat::Webp), "webp");
    }
}
