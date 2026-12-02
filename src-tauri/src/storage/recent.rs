//! Lecture des captures récentes d'un dossier (jalon E2).
//!
//! Objectif : alimenter la grille « Captures récentes » de l'Accueil. On se
//! contente de **lister le dossier d'enregistrement** : pas de base de données
//! tant que le jalon H ne l'exige pas.

use std::path::Path;
use std::time::UNIX_EPOCH;

use serde::Serialize;

use crate::error::{AppError, AppResult};

/// Extensions reconnues (ce que l'application sait produire).
const EXTENSIONS: [&str; 4] = ["png", "jpg", "jpeg", "webp"];

/// Métadonnées d'une capture déjà enregistrée sur le disque.
///
/// Miroir côté TypeScript : `CaptureFile` dans `src/lib/tauri.ts`.
#[derive(Debug, Clone, Serialize)]
pub struct CaptureFile {
    /// Chemin absolu du fichier.
    pub path: String,
    /// Nom du fichier seul (ex. `ScreenCapt-20261201-183045.png`).
    pub name: String,
    /// Largeur en pixels (`0` si les dimensions sont illisibles).
    pub width: u32,
    /// Hauteur en pixels (`0` si les dimensions sont illisibles).
    pub height: u32,
    /// Taille du fichier en octets.
    pub size: u64,
    /// Date de dernière modification (ms depuis l'epoch Unix).
    pub modified_ms: u64,
}

/// Liste les captures de `dir`, de la plus récente à la plus ancienne.
pub fn list(dir: &Path, limit: usize) -> AppResult<Vec<CaptureFile>> {
    let entries = match std::fs::read_dir(dir) {
        Ok(entries) => entries,
        // Dossier absent (premier lancement) : ce n'est pas une erreur.
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(AppError::Io(e)),
    };

    let mut files: Vec<CaptureFile> = entries
        .filter_map(|entry| entry.ok())
        .filter_map(|entry| describe(&entry.path()))
        .collect();

    files.sort_by_key(|a| std::cmp::Reverse(a.modified_ms));
    files.truncate(limit);
    Ok(files)
}

/// Décrit un fichier s'il s'agit d'une capture reconnue, sinon `None`.
fn describe(path: &Path) -> Option<CaptureFile> {
    let extension = path.extension()?.to_str()?.to_ascii_lowercase();
    if !EXTENSIONS.contains(&extension.as_str()) {
        return None;
    }

    let metadata = std::fs::metadata(path).ok()?;
    if !metadata.is_file() {
        return None;
    }

    // `image_dimensions` ne lit que l'en-tête : peu coûteux, même sur des
    // dizaines de fichiers. En cas d'échec (fichier corrompu), on renvoie 0 × 0
    // plutôt que d'échouer : une vignette vaut mieux qu'une erreur globale.
    let (width, height) = image::image_dimensions(path).unwrap_or((0, 0));

    let modified_ms = metadata
        .modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0);

    Some(CaptureFile {
        path: path.to_string_lossy().into_owned(),
        name: path.file_name()?.to_string_lossy().into_owned(),
        width,
        height,
        size: metadata.len(),
        modified_ms,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Dossier temporaire unique au processus et au test.
    fn temp_dir(tag: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "screencapt-test-{tag}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// Écrit un vrai PNG minuscule (l'encodage PNG est déjà une dépendance).
    fn write_png(path: &Path, width: u32, height: u32) {
        let pixels = image::RgbaImage::from_pixel(width, height, image::Rgba([10, 20, 30, 255]));
        pixels.save(path).unwrap();
    }

    #[test]
    fn lists_only_images_and_reads_their_dimensions() {
        let dir = temp_dir("recent");
        write_png(&dir.join("ScreenCapt-a.png"), 4, 3);
        std::fs::write(dir.join("notes.txt"), b"pas une image").unwrap();

        let files = list(&dir, 10).unwrap();

        assert_eq!(files.len(), 1, "seules les captures doivent être listées");
        assert_eq!(files[0].name, "ScreenCapt-a.png");
        assert_eq!(files[0].width, 4);
        assert_eq!(files[0].height, 3);
        assert_eq!(
            files[0].size,
            std::fs::metadata(dir.join("ScreenCapt-a.png")).unwrap().len()
        );

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_missing_directory_yields_an_empty_list() {
        let dir = std::env::temp_dir().join("screencapt-test-absent-xyz");
        let _ = std::fs::remove_dir_all(&dir);

        assert!(list(&dir, 5).unwrap().is_empty());
    }
}
