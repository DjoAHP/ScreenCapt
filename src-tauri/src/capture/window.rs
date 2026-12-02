//! Capture de fenêtre (jalon F).
//!
//! - F1 : trouver la fenêtre **sous le curseur** (hors fenêtres ScreenCapt) ;
//! - F2 : la capturer via `PrintWindow`.
//!
//! La résolution se fait en remontant la **chaîne Z-order** (`GW_HWNDNEXT`) à
//! partir de la fenêtre renvoyée par `WindowFromPoint` (qui est notre overlay).
//! On ignore toute fenêtre appartenant à notre propre process, les fenêtres
//! invisibles / réduites / « cloaked » (UWP, bureaux virtuels), et celles sans
//! surface. On ne retient que le **top-level** (`GetAncestor(GA_ROOT)`).

use std::ffi::c_void;

use serde::Serialize;

use windows::Win32::Foundation::{HWND, POINT, RECT};
use windows::Win32::Graphics::Dwm::{
    DwmGetWindowAttribute, DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS,
};
use windows::Win32::Graphics::Gdi::{
    CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, GetDC, ReleaseDC, SelectObject,
    BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, HDC, HGDIOBJ,
};
use windows::Win32::Storage::Xps::{PrintWindow, PRINT_WINDOW_FLAGS};
use windows::Win32::System::Threading::GetCurrentProcessId;
use windows::Win32::UI::WindowsAndMessaging::{
    GetAncestor, GetCursorPos, GetWindow, GetWindowRect, GetWindowTextW,
    GetWindowThreadProcessId, IsIconic, IsWindowVisible, WindowFromPoint, GA_ROOT, GW_HWNDNEXT,
    PW_RENDERFULLCONTENT,
};

use crate::capture::CaptureImage;
use crate::error::{AppError, AppResult};

/// Métadonnées de la fenêtre cible, transmises au frontend.
///
/// Coordonnées en pixels **physiques** du bureau virtuel (origine = coin
/// haut-gauche de l'ensemble des écrans). L'overlay les convertit en coordonnées
/// locales (`to_local`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct WindowInfo {
    pub title: String,
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

/// Rectangle en pixels (unité implicite, cohérente avec l'appelant).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Bounds {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

/// Convertit un rectangle du **bureau virtuel** (physique) en coordonnées
/// **locales** à un moniteur, puis en pixels **logiques** (CSS) via l'échelle.
///
/// `scale` = facteur DPI effectif du moniteur (1.0 = 96 DPI). Pure et testable.
pub fn to_local(bounds: Bounds, origin_x: i32, origin_y: i32, scale: f64) -> Bounds {
    let s = if scale > 0.0 { scale } else { 1.0 };
    Bounds {
        x: (((bounds.x - origin_x) as f64) / s).round() as i32,
        y: (((bounds.y - origin_y) as f64) / s).round() as i32,
        width: ((bounds.width as f64) / s).round() as i32,
        height: ((bounds.height as f64) / s).round() as i32,
    }
}

/// Rectangle effectif d'une fenêtre (bornes **DWM**, qui excluent l'ombre).
fn bounds_of(hwnd: HWND) -> Option<Bounds> {
    let mut rect = RECT::default();
    let size = std::mem::size_of::<RECT>() as u32;

    let dwm_ok = unsafe {
        DwmGetWindowAttribute(
            hwnd,
            DWMWA_EXTENDED_FRAME_BOUNDS,
            &mut rect as *mut _ as *mut c_void,
            size,
        )
        .is_ok()
    };

    if !dwm_ok && unsafe { GetWindowRect(hwnd, &mut rect) }.is_err() {
        return None;
    }

    let width = rect.right - rect.left;
    let height = rect.bottom - rect.top;
    if width <= 0 || height <= 0 {
        return None;
    }
    Some(Bounds {
        x: rect.left,
        y: rect.top,
        width,
        height,
    })
}

/// La fenêtre est-elle une cible pertinente pour ce point précis ?
fn is_selectable(hwnd: HWND, point: POINT) -> bool {
    unsafe {
        if hwnd.is_invalid() || !IsWindowVisible(hwnd).as_bool() || IsIconic(hwnd).as_bool() {
            return false;
        }

        // Ignore les fenêtres de notre propre application (overlay, aperçu,
        // fenêtre principale) : elles sont au-dessus et ne sont pas des cibles.
        let mut pid = 0u32;
        let _ = GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if pid == GetCurrentProcessId() {
            return false;
        }

        // Fenêtres « cloaked » (UWP non affichées, autres bureaux virtuels).
        let mut cloaked = 0u32;
        let cloaked_ok = DwmGetWindowAttribute(
            hwnd,
            DWMWA_CLOAKED,
            &mut cloaked as *mut _ as *mut c_void,
            std::mem::size_of::<u32>() as u32,
        )
        .is_ok();
        if cloaked_ok && cloaked != 0 {
            return false;
        }
    }

    // Le curseur doit tomber dans le rectangle de la fenêtre.
    match bounds_of(hwnd) {
        Some(b) => {
            point.x >= b.x
                && point.x < b.x + b.width
                && point.y >= b.y
                && point.y < b.y + b.height
        }
        None => false,
    }
}

/// Titre de la fenêtre (chaîne vide si absent).
fn title_of(hwnd: HWND) -> String {
    let mut buffer = [0u16; 512];
    let len = unsafe { GetWindowTextW(hwnd, &mut buffer) } as usize;
    String::from_utf16_lossy(&buffer[..len])
}

/// Résout la fenêtre sous le curseur et son rectangle (pixels du bureau
/// virtuel). Renvoie aussi le `HWND` pour la capture.
fn resolve() -> AppResult<(HWND, WindowInfo)> {
    let mut point = POINT::default();
    unsafe {
        GetCursorPos(&mut point).map_err(|e| AppError::Message(format!("GetCursorPos : {e}")))?;
    }

    // `WindowFromPoint` renvoie la fenêtre **enfant** au sommet du point (le
    // WebView2 de notre overlay). On remonte d'abord à sa fenêtre de **premier
    // niveau** (`GA_ROOT`) : `GetWindow(GW_HWNDNEXT)` parcourt les *enfants* sur
    // un enfant, et les fenêtres de **premier plan** sur une fenêtre racine.
    // Sans cette remontée, la boucle restait bloquée parmi les enfants de
    // l'overlay et ne trouvait jamais la fenêtre utilisateur.
    let mut hwnd = unsafe { GetAncestor(WindowFromPoint(point), GA_ROOT) };

    while !hwnd.is_invalid() {
        if is_selectable(hwnd, point) {
            let b = bounds_of(hwnd)
                .ok_or_else(|| AppError::Message("Fenêtre cible sans rectangle.".into()))?;
            return Ok((
                hwnd,
                WindowInfo {
                    title: title_of(hwnd),
                    x: b.x,
                    y: b.y,
                    width: b.width,
                    height: b.height,
                },
            ));
        }

        // `GetWindow` renvoie un `Result` (fenêtre suivante ou erreur en fin de
        // chaîne) : on s'arrête proprement.
        match unsafe { GetWindow(hwnd, GW_HWNDNEXT) } {
            Ok(next) => hwnd = next,
            Err(_) => break,
        }
    }

    Err(AppError::Message(
        "Aucune fenêtre sélectionnable sous le curseur.".into(),
    ))
}

/// Fenêtre sous le curseur (pour la surbrillance de l'overlay).
pub fn under_cursor() -> AppResult<WindowInfo> {
    resolve().map(|(_, info)| info)
}

/// Capture la fenêtre sous le curseur via `PrintWindow`.
///
/// Renvoie l'image **et** la fenêtre résolue (pour positionner l'aperçu).
pub fn capture_under_cursor() -> AppResult<(CaptureImage, WindowInfo)> {
    let (hwnd, info) = resolve()?;
    let image = capture_window(hwnd, info.width, info.height)?;
    Ok((image, info))
}

/// Capture une fenêtre dans un DIB 32 bits top-down via `PrintWindow`.
///
/// Duplique volontairement la mécanique GDI de `screen.rs` : les deux chemins
/// diffèrent (BitBlt d'écran vs PrintWindow) et seront remplacés par WGC, on
/// évite une abstraction prématurée.
fn capture_window(hwnd: HWND, width: i32, height: i32) -> AppResult<CaptureImage> {
    if width <= 0 || height <= 0 {
        return Err(AppError::Message("Dimensions de fenêtre invalides.".into()));
    }

    let screen_dc: HDC = unsafe { GetDC(None) };
    if screen_dc.is_invalid() {
        return Err(AppError::Message("GetDC a échoué.".into()));
    }

    let mem_dc = unsafe { CreateCompatibleDC(Some(screen_dc)) };
    if mem_dc.is_invalid() {
        unsafe { ReleaseDC(None, screen_dc) };
        return Err(AppError::Message("CreateCompatibleDC a échoué.".into()));
    }

    let info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: width,
            biHeight: -height, // négatif = top-down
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

    // Sélectionne le bitmap dans le DC mémoire : `PrintWindow` écrira dedans.
    let old_obj = unsafe { SelectObject(mem_dc, HGDIOBJ(dib.0)) };

    // `PW_RENDERFULLCONTENT` force le rendu complet (fenêtres DWM/accélérées).
    let printed = unsafe { PrintWindow(hwnd, mem_dc, PRINT_WINDOW_FLAGS(PW_RENDERFULLCONTENT)) };

    let result = if printed.as_bool() {
        let len = (width as usize) * 4 * (height as usize);
        let slice = unsafe { std::slice::from_raw_parts(bits_ptr as *const u8, len) };
        Ok(CaptureImage {
            width,
            height,
            pixels: slice.to_vec(),
        })
    } else {
        Err(AppError::Message(
            "PrintWindow a échoué (fenêtre accélérée GPU ?).".into(),
        ))
    };

    // Nettoyage : le bitmap doit être désélectionné avant suppression.
    unsafe {
        SelectObject(mem_dc, old_obj);
        let _ = DeleteObject(HGDIOBJ(dib.0));
        let _ = DeleteDC(mem_dc);
        ReleaseDC(None, screen_dc);
    }

    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn to_local_identity_on_the_primary_monitor() {
        let b = Bounds { x: 100, y: 50, width: 400, height: 300 };
        assert_eq!(to_local(b, 0, 0, 1.0), b);
    }

    #[test]
    fn to_local_subtracts_the_monitor_origin_and_scales() {
        let b = Bounds { x: 2020, y: 120, width: 800, height: 600 };
        let local = to_local(b, 1920, 0, 2.0);
        assert_eq!(local, Bounds { x: 50, y: 60, width: 400, height: 300 });
    }

    #[test]
    fn to_local_treats_a_zero_scale_as_identity() {
        let b = Bounds { x: 10, y: 10, width: 20, height: 20 };
        assert_eq!(to_local(b, 0, 0, 0.0), b);
    }
}
