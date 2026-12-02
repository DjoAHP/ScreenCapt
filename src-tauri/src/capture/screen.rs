//! Capture de pixels via l'API **GDI** (Graphics Device Interface, la couche
//! graphique historique de Windows).
//!
//! Déroulé d'une capture :
//! 1. `GetDC`             → un « device context » (DC) représentant l'écran ;
//! 2. `CreateCompatibleDC` → un DC mémoire, pour dessiner hors écran ;
//! 3. `CreateDIBSection`  → un bitmap dont on obtient un **pointeur direct**
//!    sur les pixels (contrairement à `GetDIBits`, pas besoin de désélectionner
//!    le bitmap avant de lire) ;
//! 4. `BitBlt`            → copie du contenu de l'écran vers ce bitmap ;
//! 5. copie mémoire des pixels dans un `Vec<u8>` (avant de libérer le bitmap).
//!
//! ⚠ Cette approche sera remplacée à terme par `Windows.Graphics.Capture`
//! (plus fiable avec les jeux/overlays et la protection de contenu). GDI reste
//! le **repli** simple et universel.

use std::ffi::c_void;

use windows::Win32::Graphics::Gdi::{
    BitBlt, CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, GetDC, ReleaseDC,
    SelectObject, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, HDC, HGDIOBJ, SRCCOPY,
};

use crate::capture::{CaptureImage, CaptureRegion, Capturer};
use crate::error::{AppError, AppResult};

/// Implémentation GDI du trait `Capturer`.
///
/// Zéro donnée interne : chaque capture récupère et libère ses ressources.
/// On pourra plus tard transformer ce type en gestionnaire de ressources
/// persistantes (un DC écran réutilisé) sans changer la signature publique.
pub struct GdiCapturer;

impl Capturer for GdiCapturer {
    fn capture_region(&self, region: CaptureRegion) -> AppResult<CaptureImage> {
        if region.width <= 0 || region.height <= 0 {
            return Err(AppError::Message(
                "Région de capture invalide (dimensions nulles ou négatives).".into(),
            ));
        }

        // --- 1. DC de l'écran entier (None = écran complet du bureau virtuel).
        let screen_dc: HDC = unsafe { GetDC(None) };
        if screen_dc.is_invalid() {
            return Err(AppError::Message("GetDC a échoué.".into()));
        }

        // --- 2. DC mémoire, compatible avec l'écran.
        let mem_dc: HDC = unsafe { CreateCompatibleDC(Some(screen_dc)) };
        if mem_dc.is_invalid() {
            unsafe { ReleaseDC(None, screen_dc) };
            return Err(AppError::Message("CreateCompatibleDC a échoué.".into()));
        }

        // --- 3. Bitmap DIB 32 bits, top-down (biHeight négatif) → les lignes
        //     sont stockées de haut en bas, exactement comme on les affichera.
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: region.width,
                biHeight: -region.height, // négatif = top-down
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };

        let mut bits_ptr: *mut c_void = std::ptr::null_mut();
        let dib = unsafe {
            CreateDIBSection(Some(screen_dc), &info, DIB_RGB_COLORS, &mut bits_ptr, None, 0)
        };
        let dib = match dib {
            Ok(h) if !h.is_invalid() && !bits_ptr.is_null() => h,
            _ => {
                unsafe {
                    let _ = DeleteDC(mem_dc);
                    ReleaseDC(None, screen_dc);
                }
                return Err(AppError::Message("CreateDIBSection a échoué.".into()));
            }
        };

        // Sélectionne le bitmap dans le DC mémoire : `BitBlt` écrira dedans.
        let old_obj = unsafe { SelectObject(mem_dc, HGDIOBJ(dib.0)) };

        // --- 4. Copie écran → bitmap mémoire.
        let blt = unsafe {
            BitBlt(
                mem_dc,
                0,
                0,
                region.width,
                region.height,
                Some(screen_dc),
                region.x,
                region.y,
                SRCCOPY,
            )
        };

        // --- 5. Copie des pixels AVANT toute libération (le buffer disparaît
        //     avec le bitmap). On lit directement le pointeur renvoyé par GDI.
        let result = match blt {
            Ok(()) => {
                let stride = region.width as usize * 4;
                let len = stride * region.height as usize;
                let slice = unsafe { std::slice::from_raw_parts(bits_ptr as *const u8, len) };
                Ok(CaptureImage {
                    width: region.width,
                    height: region.height,
                    pixels: slice.to_vec(),
                })
            }
            Err(e) => Err(AppError::Message(format!("BitBlt : {e}"))),
        };

        // --- Nettoyage : on remet l'ancien objet, puis on libère tout. L'ordre
        //     est important : le bitmap doit être désélectionné avant suppression.
        unsafe {
            SelectObject(mem_dc, old_obj);
            let _ = DeleteObject(HGDIOBJ(dib.0));
            let _ = DeleteDC(mem_dc);
            ReleaseDC(None, screen_dc);
        }

        result
    }
}
