//! Service de capture d'écran.
//!
//! Ce module regroupe tout ce qui touche à la capture :
//! - `monitor.rs` : énumération des moniteurs (rects, DPI, moniteur du curseur) ;
//! - `screen.rs`  : capture des pixels via GDI ;
//! - `encode.rs`  : écriture des pixels capturés dans un fichier PNG.
//!
//! Principe : le reste du backend dépend d'une **abstraction** (trait
//! `Capturer`), pas d'une implémentation concrète (GDI aujourd'hui,
//! Windows.Graphics.Capture plus tard). Cela permet de remplacer le moteur de
//! capture sans toucher au code appelant.

pub mod encode;
pub mod monitor;
pub mod region;
pub mod screen;
pub mod window;

use crate::capture::monitor::MonitorInfo;
use crate::capture::screen::GdiCapturer;
use crate::error::AppResult;

/// Rectangle en **pixels physiques**, exprimé dans le repère du bureau virtuel
/// (origine = coin haut-gauche de l'ensemble des écrans).
#[derive(Debug, Clone, Copy)]
pub struct CaptureRegion {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

/// Image capturée, gardée en mémoire avant encodage.
///
/// Format natif de GDI : **BGRA** (Bleu, Vert, Rouge, Alpha), 8 bits par canal,
/// lignes ordonnées de haut en bas, sans remplissage (`stride = width * 4`).
pub struct CaptureImage {
    pub width: i32,
    pub height: i32,
    pub pixels: Vec<u8>,
}

impl CaptureImage {
    /// Convertit les pixels BGRA en **RGBA opaque** (format attendu par un PNG).
    ///
    /// On échange les canaux rouge et bleu, et on force l'alpha à 255 : l'écran
    /// n'a pas de transparence, GDI laisse l'octet alpha à 0.
    pub fn to_rgba(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(self.pixels.len());
        for px in self.pixels.as_chunks::<4>().0 {
            out.push(px[2]); // Rouge (3e octet BGRA)
            out.push(px[1]); // Vert
            out.push(px[0]); // Bleu (1er octet BGRA)
            out.push(255); // Alpha opaque
        }
        out
    }
}

/// Abstraction d'un moteur de capture.
pub trait Capturer {
    /// Capture une région de l'écran et renvoie ses pixels bruts.
    fn capture_region(&self, region: CaptureRegion) -> AppResult<CaptureImage>;
}

/// Capture le moniteur **sous le curseur** (« moniteur actif », décision
/// Phase 1 §2) et renvoie l'image **avec** les métadonnées du moniteur.
///
/// Le `MonitorInfo` sert ensuite à positionner l'aperçu flottant.
pub fn active_image() -> AppResult<(CaptureImage, MonitorInfo)> {
    let monitor = monitor::under_cursor()?;
    let region = CaptureRegion {
        x: monitor.x,
        y: monitor.y,
        width: monitor.width,
        height: monitor.height,
    };
    let image = GdiCapturer.capture_region(region)?;
    Ok((image, monitor))
}
