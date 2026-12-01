//! Encodage d'une image capturée vers un fichier **PNG**.
//!
//! On s'appuie sur le crate `image`, qui détecte le format à partir de
//! l'extension du chemin (`... .png` → PNG). Pour changer de format plus tard
//! (JPEG, WebP…), il suffira de faire varier l'extension transmise.

use std::path::{Path, PathBuf};

use crate::capture::CaptureImage;
use crate::error::{AppError, AppResult};

/// Écrit `image` dans `path` au format déduit de l'extension.
///
/// Le PNG attend des pixels **RGBA** : on convertit d'abord le BGRA natif de
/// GDI, puis on construit le tampon `image` et on l'enregistre.
pub fn save_png(image: &CaptureImage, path: &Path) -> AppResult<()> {
    let rgba = image.to_rgba();

    // `from_raw` échoue si la longueur du tampon ne correspond pas exactement à
    // `largeur * hauteur * 4` octets : c'est notre garde-fou de cohérence.
    let buffer = image::RgbaImage::from_raw(
        image.width as u32,
        image.height as u32,
        rgba,
    )
    .ok_or_else(|| AppError::Message("Tampon de pixels incohérent.".into()))?;

    buffer
        .save(path)
        .map_err(|e| AppError::Message(format!("Écriture PNG : {e}")))?;

    Ok(())
}

/// Écrit `image` dans un PNG **temporaire horodaté** (dossier temp) et renvoie
/// son chemin.
///
/// Le nom unique (nanosecondes) évite qu'une WebView ne réaffiche une image
/// mise en cache sous le même chemin.
pub fn save_temp_png(image: &CaptureImage) -> AppResult<PathBuf> {
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let path = std::env::temp_dir().join(format!("screencapt-{stamp}.png"));
    save_png(image, &path)?;
    Ok(path)
}
