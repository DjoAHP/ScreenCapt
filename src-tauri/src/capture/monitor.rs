//! Énumération des moniteurs : rectangles, DPI effectif, moniteur du curseur.
//!
//! S'appuie sur les API Win32 :
//! - `EnumDisplayMonitors` : liste tous les moniteurs connectés ;
//! - `GetMonitorInfoW` : rectangle + nom + drapeaux d'un moniteur ;
//! - `GetDpiForMonitor` : facteur d'échelle (mise à l'échelle Windows) ;
//! - `GetCursorPos` + `MonitorFromPoint` : moniteur sous la souris.

use serde::Serialize;

// Depuis windows 0.62, `BOOL` n'est plus dans `Win32::Foundation` : il est
// défini dans le crate `windows-core`, ré-exporté ici sous `windows::core`.
use windows::core::BOOL;
use windows::Win32::Foundation::{LPARAM, POINT, RECT};
use windows::Win32::Graphics::Gdi::{
    EnumDisplayMonitors, GetMonitorInfoW, MonitorFromPoint, HDC, HMONITOR, MONITORINFO,
    MONITORINFOEXW, MONITOR_DEFAULTTONEAREST,
};
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::WindowsAndMessaging::GetCursorPos;

use crate::error::{AppError, AppResult};

/// Drapeau renvoyé par `GetMonitorInfoW` quand le moniteur est le principal.
/// (Valeur de `MONITORINFOF_PRIMARY`.)
const MONITORINFOF_PRIMARY: u32 = 0x0000_0001;

/// Métadonnées d'un moniteur, transmises au frontend.
///
/// `#[derive(Serialize)]` génère automatiquement le code qui convertit cette
/// structure Rust en objet JSON — pas besoin de l'écrire à la main.
#[derive(Debug, Clone, Serialize)]
pub struct MonitorInfo {
    /// Handle natif du moniteur (`HMONITOR` converti en entier).
    pub handle: isize,
    /// Nom du périphérique, ex. `\\.\DISPLAY1` (utile pour créer un DC GDI).
    pub name: String,
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    /// Facteur d'échelle effectif : 1.0 = 96 DPI, 1.5 = 150 %, 2.0 = 200 %…
    pub scale: f64,
    /// `true` si c'est le moniteur principal de Windows.
    pub is_primary: bool,
}

/// Retourne la liste de tous les moniteurs connectés.
pub fn list() -> AppResult<Vec<MonitorInfo>> {
    let mut monitors: Vec<MonitorInfo> = Vec::new();

    // Callback appelée par Windows pour CHAQUE moniteur. Doit être une
    // fonction `unsafe extern "system"` (convention d'appel Windows).
    // On lui transmet l'adresse de `monitors` via le paramètre `LPARAM`.
    unsafe extern "system" fn callback(
        hmonitor: HMONITOR,
        _hdc: HDC,
        _rect: *mut RECT,
        data: LPARAM,
    ) -> BOOL {
        // Reconstitue une référence mutable vers notre Vec à partir de l'entier.
        // Déréférencer un pointeur brut est une opération `unsafe` : on doit
        // l'entourer explicitement. On garantit ici que `monitors` reste vivant
        // pendant toute la durée de l'énumération (il vit dans `list`).
        let monitors = unsafe { &mut *(data.0 as *mut Vec<MonitorInfo>) };
        if let Some(info) = info_from_handle(hmonitor) {
            monitors.push(info);
        }
        // Renvoyer une valeur non nulle demande de continuer l'énumération.
        BOOL(1)
    }

    let data = LPARAM(&mut monitors as *mut _ as isize);
    // `EnumDisplayMonitors` renvoie un `BOOL` (comme `GetMonitorInfoW`) :
    // non nul = succès. On le convertit en `bool` via `.as_bool()`.
    let ok = unsafe { EnumDisplayMonitors(None, None, Some(callback), data) };
    if !ok.as_bool() {
        return Err(AppError::Message("EnumDisplayMonitors a échoué.".into()));
    }

    Ok(monitors)
}

/// Retourne le moniteur actuellement sous le curseur de la souris.
pub fn under_cursor() -> AppResult<MonitorInfo> {
    let mut point = POINT::default();
    unsafe {
        GetCursorPos(&mut point)
            .map_err(|e| AppError::Message(format!("GetCursorPos : {e}")))?;
        let hmonitor = MonitorFromPoint(point, MONITOR_DEFAULTTONEAREST);
        info_from_handle(hmonitor)
            .ok_or_else(|| AppError::Message("Moniteur sous le curseur introuvable.".into()))
    }
}

/// Construit les métadonnées d'un moniteur à partir de son handle natif.
fn info_from_handle(hmonitor: HMONITOR) -> Option<MonitorInfo> {
    // `MONITORINFOEXW` étend `MONITORINFO` avec le nom du périphérique.
    let mut info = MONITORINFOEXW::default();
    info.monitorInfo.cbSize = std::mem::size_of::<MONITORINFOEXW>() as u32;

    // On passe l'adresse du champ `monitorInfo` (premier champ, donc au même
    // emplacement mémoire que la structure) sous forme de `*mut MONITORINFO`.
    let ptr: *mut MONITORINFO = &mut info.monitorInfo;
    let ok = unsafe { GetMonitorInfoW(hmonitor, ptr) };
    if !ok.as_bool() {
        return None;
    }

    let rect = info.monitorInfo.rcMonitor;
    Some(MonitorInfo {
        handle: hmonitor.0 as isize,
        name: utf16_to_string(&info.szDevice),
        x: rect.left,
        y: rect.top,
        width: rect.right - rect.left,
        height: rect.bottom - rect.top,
        scale: scale_for(hmonitor),
        is_primary: (info.monitorInfo.dwFlags & MONITORINFOF_PRIMARY) != 0,
    })
}

/// Facteur d'échelle effectif du moniteur (1.0 si l'API échoue).
fn scale_for(hmonitor: HMONITOR) -> f64 {
    let mut dpi_x = 96u32;
    let mut dpi_y = 96u32;
    match unsafe { GetDpiForMonitor(hmonitor, MDT_EFFECTIVE_DPI, &mut dpi_x, &mut dpi_y) } {
        Ok(()) => f64::from(dpi_x) / 96.0,
        Err(_) => 1.0,
    }
}

/// Convertit une chaîne UTF-16 terminée par zéro en `String`.
fn utf16_to_string(buffer: &[u16]) -> String {
    let end = buffer.iter().position(|&c| c == 0).unwrap_or(buffer.len());
    String::from_utf16_lossy(&buffer[..end])
}
