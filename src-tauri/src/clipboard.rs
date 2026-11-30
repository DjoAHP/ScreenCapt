//! Copie d'une image vers le **presse-papier Windows**, sans dépendance externe.
//!
//! Format déposé : **`CF_DIB`** (un bitmap « device-independent »), celui que
//! comprennent Paint, Photoshop, Word, etc. Un `CF_DIB` = un en-tête
//! `BITMAPINFOHEADER` (40 octets, sans palette pour du 32 bits) suivi des pixels
//! **rangée par rangée, de bas en haut** (convention des DIB).
//!
//! Les pixels capturés par GDI sont déjà en **BGRA** — exactement l'ordre attendu
//! par un DIB 32 bits — donc il n'y a **qu'un miroir vertical** à faire, pas
//! d'échange de canaux.

use windows::Win32::Foundation::{GlobalFree, HANDLE, HGLOBAL};
use windows::Win32::Graphics::Gdi::{BITMAPINFOHEADER, BI_RGB};
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData,
};
use windows::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};
use windows::Win32::System::Ole::CF_DIB;

use crate::capture::CaptureImage;
use crate::error::{AppError, AppResult};

/// Place `image` dans le presse-papier au format `CF_DIB`.
pub fn copy_image(image: &CaptureImage) -> AppResult<()> {
    // --- 1. Construire l'en-tête DIB. `biHeight` positif = rangées bottom-up.
    let header = BITMAPINFOHEADER {
        biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
        biWidth: image.width,
        biHeight: image.height,
        biPlanes: 1,
        biBitCount: 32,
        biCompression: BI_RGB.0,
        ..Default::default()
    };
    let stride = image.width as usize * 4;
    let pixels_bytes = stride * image.height as usize;
    let total = std::mem::size_of::<BITMAPINFOHEADER>() + pixels_bytes;

    // --- 2. Allouer un bloc de mémoire « globale » déplaçable (requis par le
    //     presse-papier, qui doit pouvoir se réapproprier le bloc).
    let hmem: HGLOBAL = unsafe { GlobalAlloc(GMEM_MOVEABLE, total) }
        .map_err(|e| AppError::Message(format!("GlobalAlloc : {e}")))?;

    // --- 3. Verrouiller le bloc pour obtenir un pointeur, puis y écrire
    //     l'en-tête et les pixels (miroir vertical : dernière ligne d'abord).
    unsafe {
        let base = GlobalLock(hmem) as *mut u8;
        if base.is_null() {
            let _ = GlobalFree(Some(hmem));
            return Err(AppError::Message("GlobalLock a échoué.".into()));
        }

        std::ptr::copy_nonoverlapping(
            (&header as *const BITMAPINFOHEADER).cast::<u8>(),
            base,
            std::mem::size_of::<BITMAPINFOHEADER>(),
        );

        let src = image.pixels.as_ptr();
        let dst_pixels = base.add(std::mem::size_of::<BITMAPINFOHEADER>());
        for row in 0..image.height as usize {
            let src_row = src.add((image.height as usize - 1 - row) * stride);
            std::ptr::copy_nonoverlapping(src_row, dst_pixels.add(row * stride), stride);
        }

        // Déverrouille : le bloc reste valide, mais n'est plus « épinglé ».
        let _ = GlobalUnlock(hmem);
    }

    // --- 4. Ouvrir le presse-papier (il peut être verrouillé par une autre app :
    //     on réessaie quelques fois).
    open_clipboard()?;

    // --- 5. Vider l'ancien contenu puis déposer notre bloc. Dès que
    //     `SetClipboardData` réussit, **Windows devient propriétaire** du bloc :
    //     on ne doit surtout pas le libérer nous-mêmes.
    let mut error: Option<AppError> = None;
    if let Err(e) = unsafe { EmptyClipboard() } {
        error = Some(AppError::Message(format!("EmptyClipboard : {e}")));
    } else if let Err(e) = unsafe { SetClipboardData(CF_DIB.0 as u32, Some(HANDLE(hmem.0))) } {
        error = Some(AppError::Message(format!("SetClipboardData : {e}")));
    }

    unsafe {
        let _ = CloseClipboard();
    }

    match error {
        None => Ok(()),
        Some(e) => {
            // Dépôt échoué → la propriété n'a pas été transférée, on libère.
            unsafe {
                let _ = GlobalFree(Some(hmem));
            }
            Err(e)
        }
    }
}

/// Ouvre le presse-papier, avec quelques tentatives (il peut être occupé).
fn open_clipboard() -> AppResult<()> {
    for _ in 0..10 {
        if unsafe { OpenClipboard(None) }.is_ok() {
            return Ok(());
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    Err(AppError::Message(
        "Impossible d'ouvrir le presse-papier (occupé ?).".into(),
    ))
}
