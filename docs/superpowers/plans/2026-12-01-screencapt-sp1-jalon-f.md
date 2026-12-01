# Jalon F — Capture de fenêtre — Plan d'implémentation

> **For agentic workers:** Ce document est le plan détaillé du **jalon F** de SP1.
> Implémenter **tâche par tâche**, en s'arrêtant pour vérification sous Windows
> entre les tâches. Le code s'édite sous **WSL** ; `cargo`/`npm run build` se
> lancent sous **Windows (PowerShell)**.

**Goal :** capturer une **fenêtre** choisie par l'utilisateur : un sélecteur au
survol (F1) surligne la fenêtre sous le curseur, un clic capture cette fenêtre
via `PrintWindow` (F2) et alimente le **même flux** que la capture d'écran
(copie auto → aperçu flottant → enregistrement).

**Architecture :** trois pièces :
1. `capture/window.rs` — résolution de la fenêtre sous le curseur (Win32) et
   capture `PrintWindow` ; la partie pure (conversion de coordonnées) est testée.
2. `overlay.rs` + fenêtre Tauri `overlay` (React) — overlay **transparent**
   couvrant le moniteur sous le curseur, qui suit la souris et dessine le
   rectangle de surbrillance ; c'est lui qui reçoit le clic.
3. Déclencheurs : carte « Fenêtre » de l'Accueil, raccourci global
   (`settings.hotkeys.window`) et entrée du tray.

Choix : **overlay sur le moniteur actif uniquement** (pas le bureau virtuel
entier) — réutilise `MonitorInfo` (origine + échelle DPI) déjà en place et
élimine la gestion DPI mixte.

**Tech Stack :** Rust (`windows` 0.62 : `Win32::Graphics::Dwm`, `Win32::Graphics::Gdi::PrintWindow`,
`Win32::UI::WindowsAndMessaging`, `Win32::System::Threading`), Tauri 2 (fenêtre
transparente `alwaysOnTop`), React + Tailwind.

**Décision de méthode (écart assumé) :** le sélecteur maintient l'overlay
**au-dessus** du bureau, donc `WindowFromPoint` renvoie d'abord **notre** overlay.
On ne cherche pas à obtenir le `HWND` de l'overlay (couplage fragile avec Tauri) :
on **ignore toute fenêtre appartenant à notre process** (`GetCurrentProcessId`) et
on remonte la chaîne Z-order (`GetWindow(.., GW_HWNDNEXT)`) jusqu'à la première
fenêtre « sélectionnable ». C'est robuste et évite un couplage de types.

**Décision de méthode :** la capture se fait par `PrintWindow(hwnd, dc, PW_RENDERFULLCONTENT)`.
Elle échoue sur certaines fenêtres accélérées GPU (Chrome/Electron/UWP) : le
repli **WGC** viendra dans un jalon dédié.

**Hors périmètre :** WGC, capture de zone (jalon G), sélection multi-moniteurs,
sélection d'enfants (toujours le **top-level** via `GetAncestor(GA_ROOT)`).

---

## Structure des fichiers

| Fichier | Rôle | Action |
|---|---|---|
| `src-tauri/Cargo.toml` | features `windows` supplémentaires | Modifier |
| `src-tauri/src/capture/window.rs` | résolution + capture fenêtre | Créer |
| `src-tauri/src/capture/mod.rs` | exposer `pub mod window;` | Modifier |
| `src-tauri/src/overlay.rs` | montrer/cacher/dessiner l'overlay | Créer |
| `src-tauri/src/lib.rs` | modules, `manage`, `invoke_handler` | Modifier |
| `src-tauri/src/commands.rs` | commandes capture fenêtre | Modifier |
| `src-tauri/src/hotkeys.rs` | raccourcis **multi-modes** | Modifier |
| `src-tauri/src/tray.rs` | entrée « Capturer une fenêtre » active | Modifier |
| `src-tauri/tauri.conf.json` | fenêtre `overlay` | Modifier |
| `src-tauri/capabilities/default.json` | ajouter `overlay` | Modifier |
| `src/windows/OverlayWindow.tsx` | UI du sélecteur | Créer |
| `src/main.tsx` | router `overlay` | Modifier |
| `src/index.css` | classe `window-overlay` | Modifier |
| `src/lib/tauri.ts` | wrappers typés | Modifier |
| `src/views/HomeView.tsx` | carte « Fenêtre » active | Modifier |
| `docs/superpowers/plans/2026-11-30-screencapt-sp1-roadmap.md` | cocher le jalon F | Modifier |

---

## Task F1 — `capture/window.rs` : géométrie + résolution de la fenêtre

**Files :**
- Modify: `src-tauri/Cargo.toml`
- Create: `src-tauri/src/capture/window.rs`
- Modify: `src-tauri/src/capture/mod.rs`
- Modify: `src-tauri/src/lib.rs` (déclarer `mod capture` — déjà présent)

- [ ] **Step 1 : Ajouter les features `windows` nécessaires**

Dans `src-tauri/Cargo.toml`, dans la liste `features` de la dépendance
`windows`, remplacer la liste actuelle par exactement :

```toml
windows = { version = "0.62", features = [
  "Win32_Foundation",
  "Win32_Graphics_Dwm",
  "Win32_Graphics_Gdi",
  "Win32_Storage_Xps",
  "Win32_System_DataExchange",
  "Win32_System_Memory",
  "Win32_System_Ole",
  "Win32_System_SystemInformation",
  "Win32_System_Threading",
  "Win32_UI_HiDpi",
  "Win32_UI_WindowsAndMessaging",
] }
```

> Trois features **ajoutées** : `Win32_Graphics_Dwm` (`DwmGetWindowAttribute`),
> `Win32_Storage_Xps` (`PrintWindow` + `PRINT_WINDOW_FLAGS`) et
> `Win32_System_Threading` (`GetCurrentProcessId`). Signatures vérifiées dans
> `windows-0.62.2` (source du registre Cargo).

> Rappel : un commentaire `#` (pas `//`) dans un `Cargo.toml`, sinon
> `error: key with no value, expected '='`.

- [ ] **Step 2 : Écrire les tests de la partie pure**

Créer `src-tauri/src/capture/window.rs` avec le contenu complet ci-dessous. Le
test porte sur `to_local` (conversion des coordonnées physiques du bureau virtuel
vers les coordonnées **locales logiques** du moniteur).

```rust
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
        // fenêtre principale).
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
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
        GetCursorPos(&mut point)
            .map_err(|e| AppError::Message(format!("GetCursorPos : {e}")))?;
    }

    // `WindowFromPoint` renvoie la fenêtre au sommet de la pile à ce point
    // (le plus souvent notre overlay) ; on remonte ensuite la chaîne Z-order.
    let mut hwnd = unsafe { WindowFromPoint(point) };
    while !hwnd.is_invalid() {
        let root = unsafe { GetAncestor(hwnd, GA_ROOT) };
        let candidate = if root.is_invalid() { hwnd } else { root };

        if is_selectable(candidate, point) {
            let b = bounds_of(candidate)
                .ok_or_else(|| AppError::Message("Fenêtre cible sans rectangle.".into()))?;
            return Ok((
                candidate,
                WindowInfo {
                    title: title_of(candidate),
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
fn capture_window(hwnd: HWND, width: i32, height: i32) -> AppResult<CaptureImage> {
    if width <= 0 || height <= 0 {
        return Err(AppError::Message(
            "Dimensions de fenêtre invalides.".into(),
        ));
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

    let mut info = BITMAPINFO::default();
    info.bmiHeader = BITMAPINFOHEADER {
        biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
        biWidth: width,
        biHeight: -height, // négatif = top-down
        biPlanes: 1,
        biBitCount: 32,
        biCompression: BI_RGB.0,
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
```

`Capturer` n'est pas utilisé dans ce fichier : ne l'importer sous aucun nom.

- [ ] **Step 3 : Exposer le module**

Dans `src-tauri/src/capture/mod.rs`, à la liste des modules, ajouter :

```rust
pub mod window;
```

(après `pub mod screen;`).

- [ ] **Step 4 : Lancer les tests (Windows)**

```powershell
cd C:\dev\10_ScreenCapt\SceenCapt_app\src-tauri
cargo test window
```

**Attendu** : `3 passed` pour `capture::window::tests`. En cas d'erreur de
signature `windows` (comme au jalon E), corriger les appels ; les plus probable
étant `PrintWindow`/`PW_RENDERFULLCONTENT` et `GetWindowThreadProcessId` (2e
argument `Option<*mut u32>`).

- [ ] **Step 5 : Commit**

```bash
git add src-tauri/Cargo.toml src-tauri/src/capture/window.rs src-tauri/src/capture/mod.rs
git -c user.name="DjoAHP" -c user.email="djo@local" commit -m "feat(sp1-F1): résolution de la fenêtre sous le curseur + tests"
```

---

## Task F2 — fenêtre `overlay` + sélecteur React

**Files :**
- Modify: `src-tauri/tauri.conf.json`
- Modify: `src-tauri/capabilities/default.json`
- Create: `src-tauri/src/overlay.rs`
- Modify: `src-tauri/src/lib.rs`
- Modify: `src-tauri/src/commands.rs`
- Create: `src/windows/OverlayWindow.tsx`
- Modify: `src/main.tsx`
- Modify: `src/index.css`
- Modify: `src/lib/tauri.ts`

- [ ] **Step 1 : Déclarer la fenêtre `overlay`**

Dans `src-tauri/tauri.conf.json`, dans `app.windows`, ajouter cette entrée
**après** l'objet `preview` (ne pas oublier la virgule après `preview`) :

```json
      {
        "label": "overlay",
        "title": "Sélection de fenêtre",
        "width": 800,
        "height": 600,
        "resizable": false,
        "decorations": false,
        "transparent": true,
        "shadow": false,
        "alwaysOnTop": true,
        "skipTaskbar": true,
        "focus": true,
        "visible": false,
        "center": false
      }
```

- [ ] **Step 2 : Autoriser la nouvelle fenêtre**

Dans `src-tauri/capabilities/default.json`, remplacer :

```json
  "windows": ["main", "preview"],
```

par :

```json
  "windows": ["main", "preview", "overlay"],
```

- [ ] **Step 3 : Écrire `overlay.rs`**

Créer `src-tauri/src/overlay.rs` :

```rust
//! Sélecteur de fenêtre au survol (jalon F, F1).
//!
//! L'overlay est une fenêtre Tauri **transparente**, sans décorations, au-dessus
//! de tout, dimensionnée sur le **moniteur sous le curseur** au moment de
//! l'ouverture. La logique Win32 vit dans `capture::window` ; ici on ne fait que
//! positionner/afficher la fenêtre et traduire la cible en coordonnées locales.

use std::sync::Mutex;

use tauri::{AppHandle, Manager, PhysicalPosition, PhysicalSize};

use crate::capture::monitor::{self, MonitorInfo};
use crate::capture::window::{self, Bounds, WindowInfo};
use crate::error::{AppError, AppResult};

/// Moniteur couvert par l'overlay, figé à l'ouverture.
///
/// On ne le recalcule pas pendant la sélection : couvrir le moniteur du curseur
/// suffit et évite un suivi coûteux. `None` = overlay fermé.
#[derive(Default)]
pub struct PickerState(Mutex<Option<MonitorInfo>>);

/// Message du verrou empoisonné (un seul point de vérité).
const LOCK_ERR: &str = "verrou du sélecteur empoisonné";

/// Ouvre l'overlay sur le moniteur sous le curseur.
pub fn show(app: &AppHandle) -> AppResult<()> {
    let monitor = monitor::under_cursor()?;
    let window = app
        .get_webview_window("overlay")
        .ok_or_else(|| AppError::Message("Fenêtre « overlay » introuvable.".into()))?;

    window
        .set_position(PhysicalPosition::new(monitor.x, monitor.y))
        .map_err(|e| AppError::Message(format!("overlay position : {e}")))?;
    window
        .set_size(PhysicalSize::new(
            monitor.width.max(1) as u32,
            monitor.height.max(1) as u32,
        ))
        .map_err(|e| AppError::Message(format!("overlay taille : {e}")))?;

    {
        let state = app.state::<PickerState>();
        *state.0.lock().expect(LOCK_ERR) = Some(monitor);
    }

    window
        .show()
        .map_err(|e| AppError::Message(format!("overlay show : {e}")))?;
    window
        .set_focus()
        .map_err(|e| AppError::Message(format!("overlay focus : {e}")))?;
    Ok(())
}

/// Ferme l'overlay.
pub fn hide(app: &AppHandle) -> AppResult<()> {
    let state = app.state::<PickerState>();
    *state.0.lock().expect(LOCK_ERR) = None;

    if let Some(window) = app.get_webview_window("overlay") {
        window
            .hide()
            .map_err(|e| AppError::Message(format!("overlay hide : {e}")))?;
    }
    Ok(())
}

/// Fenêtre sous le curseur, en coordonnées **locales logiques** de l'overlay.
///
/// `None` quand aucune fenêtre n'est sélectionnable (bureau, barre des tâches…) :
/// ce n'est **pas** une erreur, le front ne dessine simplement rien.
pub fn target(app: &AppHandle) -> AppResult<Option<WindowInfo>> {
    let monitor = {
        // `state` doit vivre dans une locale : `MutexGuard` emprunte le `State`.
        let state = app.state::<PickerState>();
        let guard = state.0.lock().expect(LOCK_ERR);
        guard.clone()
    };

    let Some(monitor) = monitor else {
        return Ok(None);
    };

    match window::under_cursor() {
        Ok(info) => {
            let local = window::to_local(
                Bounds {
                    x: info.x,
                    y: info.y,
                    width: info.width,
                    height: info.height,
                },
                monitor.x,
                monitor.y,
                monitor.scale,
            );
            Ok(Some(WindowInfo {
                title: info.title,
                x: local.x,
                y: local.y,
                width: local.width,
                height: local.height,
            }))
        }
        Err(_) => Ok(None),
    }
}
```

- [ ] **Step 4 : Déclarer le module et l'état dans `lib.rs`**

Dans `src-tauri/src/lib.rs` :

1. Ajouter `mod overlay;` à la liste des modules (après `mod hotkeys;`).
2. Dans le bloc `.setup(...)`, **après** `crate::hotkeys::init(app)?;`, ajouter :

```rust
            // État du sélecteur de fenêtre (jalon F).
            app.manage(crate::overlay::PickerState::default());
```

3. Dans `invoke_handler`, ajouter les trois commandes (après
`commands::list_recent_captures,`) :

```rust
            commands::pick_window,
            commands::window_target,
            commands::cancel_window_pick,
```

- [ ] **Step 5 : Écrire les commandes**

Dans `src-tauri/src/commands.rs`, ajouter à la fin du fichier :

```rust
/// Ouvre le sélecteur de fenêtre (carte « Fenêtre », raccourci, tray).
#[tauri::command]
pub fn pick_window(app: tauri::AppHandle) -> AppResult<()> {
    crate::overlay::show(&app)
}

/// Fenêtre actuellement sous le curseur, en coordonnées locales de l'overlay.
#[tauri::command]
pub fn window_target(app: tauri::AppHandle) -> AppResult<Option<crate::capture::window::WindowInfo>> {
    crate::overlay::target(&app)
}

/// Annule la sélection (Échap ou clic droit).
#[tauri::command]
pub fn cancel_window_pick(app: tauri::AppHandle) -> AppResult<()> {
    crate::overlay::hide(&app)
}
```

- [ ] **Step 6 : Router la fenêtre `overlay` côté front**

Dans `src/main.tsx`, remplacer le bloc d'initialisation par :

```tsx
// `label` est fourni au démarrage par Tauri (aucun IPC).
const label = getCurrentWindow().label;

// Fonds transparents : aperçu (carte arrondie) et overlay (surbrillance seule).
if (label === "preview") {
  document.documentElement.classList.add("window-preview");
}
if (label === "overlay") {
  document.documentElement.classList.add("window-overlay");
}

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    {label === "preview" ? (
      <PreviewWindow />
    ) : label === "overlay" ? (
      <OverlayWindow />
    ) : (
      <MainWindow />
    )}
  </React.StrictMode>,
);
```

et ajouter l'import en tête :

```tsx
import OverlayWindow from "./windows/OverlayWindow";
```

- [ ] **Step 7 : CSS transparent pour l'overlay**

Dans `src/index.css`, à la suite du bloc `.window-preview`, ajouter :

```css
/* Fenêtre de sélection : fond entièrement transparent. */
.window-overlay,
.window-overlay body {
  background: transparent;
  overflow: hidden;
}
```

- [ ] **Step 8 : Écrire `OverlayWindow.tsx`**

Créer `src/windows/OverlayWindow.tsx` :

```tsx
// Sélecteur de fenêtre (jalon F) : overlay transparent plein moniteur.
//
// Le backend résout la fenêtre sous le curseur et renvoie son rectangle en
// pixels LOGIQUES locaux (déjà convertis) ; on l'interroge à intervalle court.
// Un `box-shadow` énorme assombrit tout SAUF le rectangle ciblé.
import { useEffect, useState } from "react";
import {
  cancelWindowPick,
  windowTarget,
  type WindowInfo,
} from "../lib/tauri";

/** Fréquence d'interrogation (ms) : ~22 Hz, fluide et peu coûteux. */
const POLL_MS = 45;

export default function OverlayWindow() {
  const [target, setTarget] = useState<WindowInfo | null>(null);

  // Suit la fenêtre sous le curseur.
  useEffect(() => {
    let alive = true;
    const tick = () => {
      windowTarget()
        .then((t) => {
          if (alive) setTarget(t);
        })
        .catch(() => {
          /* pas de fenêtre sélectionnable : on ne fait rien */
        });
    };
    tick();
    const id = window.setInterval(tick, POLL_MS);
    return () => {
      alive = false;
      window.clearInterval(id);
    };
  }, []);

  // `Échap` annule.
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") void cancelWindowPick();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

  return (
    <div
      className="fixed inset-0 cursor-crosshair select-none"
      onContextMenu={(e) => {
        e.preventDefault();
        void cancelWindowPick();
      }}
    >
      {target ? (
        <div
          className="pointer-events-none absolute rounded-[3px] outline-2 outline-accent"
          style={{
            left: target.x,
            top: target.y,
            width: target.width,
            height: target.height,
            boxShadow: "0 0 0 9999px rgba(0, 0, 0, 0.45)",
          }}
        >
          <span className="absolute -top-7 left-0 max-w-[70vw] truncate rounded-md bg-accent px-2 py-0.5 text-[12px] font-semibold text-canvas">
            {target.title || "(sans titre)"}
          </span>
        </div>
      ) : (
        <div className="absolute inset-0 bg-black/45" />
      )}
    </div>
  );
}
```

- [ ] **Step 9 : Ajouter les wrappers typés**

Dans `src/lib/tauri.ts`, ajouter à la fin :

```ts
/** Fenêtre cible du sélecteur (miroir de `capture::window::WindowInfo`). */
export interface WindowInfo {
  title: string;
  x: number;
  y: number;
  width: number;
  height: number;
}

/** Ouvre le sélecteur de fenêtre au survol. */
export function pickWindow(): Promise<void> {
  return invoke<void>("pick_window");
}

/** Fenêtre sous le curseur (coordonnées locales), ou `null`. */
export function windowTarget(): Promise<WindowInfo | null> {
  return invoke<WindowInfo | null>("window_target");
}

/** Annule la sélection de fenêtre. */
export function cancelWindowPick(): Promise<void> {
  return invoke<void>("cancel_window_pick");
}
```

- [ ] **Step 10 : Vérifier la compilation TS (WSL)**

```bash
cd /mnt/c/dev/10_ScreenCapt/SceenCapt_app && npx tsc --noEmit && echo "tsc OK"
```

**Attendu** : `tsc OK`.

- [ ] **Step 11 : Vérification visuelle (Windows)**

```powershell
cd C:\dev\10_ScreenCapt\SceenCapt_app
npm run tauri dev
```

Puis, dans la console de dev (ou en attendant F4), il n'y a pas encore de
déclencheur : **passer à la Task F4** avant de tester en clic. La vérification
complète de F2 se fait après F4 (voir F4 Step 5). On peut toutefois confirmer ici
que `cargo test` **passe toujours** :

```powershell
cd C:\dev\10_ScreenCapt\SceenCapt_app\src-tauri
cargo test
```

**Attendu** : `15 passed` (12 + les 3 de `capture::window`).

- [ ] **Step 12 : Commit**

```bash
git add src-tauri/tauri.conf.json src-tauri/capabilities/default.json src-tauri/src/overlay.rs src-tauri/src/lib.rs src-tauri/src/commands.rs src/windows/OverlayWindow.tsx src/main.tsx src/index.css src/lib/tauri.ts
git -c user.name="DjoAHP" -c user.email="djo@local" commit -m "feat(sp1-F2): overlay de sélection de fenêtre (surlignage au survol)"
```

---

## Task F3 — capture `PrintWindow` + confirmation

**Files :**
- Modify: `src-tauri/src/lib.rs` (invoke_handler)
- Modify: `src-tauri/src/commands.rs`
- Modify: `src/windows/OverlayWindow.tsx`

- [ ] **Step 1 : Écrire l'orchestrateur de capture fenêtre**

Dans `src-tauri/src/commands.rs`, ajouter **avant** `pick_window` :

```rust
/// Capture la fenêtre sous le curseur et affiche l'aperçu.
///
/// Partagé par le clic de l'overlay, le raccourci et le tray (jalon F).
pub fn capture_window_and_show(app: &tauri::AppHandle) -> AppResult<CaptureResult> {
    // Ferme l'overlay AVANT de capturer : rien de ScreenCapt à l'écran.
    crate::overlay::hide(app).ok();

    let (image, info) = capture::window::capture_under_cursor()?;

    // Copie automatique (comme la capture d'écran).
    if let Err(e) = crate::clipboard::copy_image(&image) {
        eprintln!("Copie automatique impossible : {e}");
    }

    let result = write_temp_png(&image)?;

    // Le curseur est resté sur la fenêtre : son moniteur sert à placer l'aperçu.
    let monitor = monitor::under_cursor()?;
    crate::preview::show(app, &result, &monitor)?;

    // Journalise le titre pour le débogage (non bloquant).
    eprintln!("Capture de fenêtre : « {} »", info.title);

    Ok(result)
}

/// Confirme la sélection : capture la fenêtre sous le curseur.
#[tauri::command]
pub fn confirm_window_pick(app: tauri::AppHandle) -> AppResult<()> {
    capture_window_and_show(&app).map(|_| ())
}
```

> `capture::window` doit être accessible : `capture` est déclaré `mod capture;`
> (privé au crate), ce qui suffit ici (même crate). `use crate::capture::{self, encode, CaptureImage};`
> est déjà en tête de `commands.rs`.

- [ ] **Step 2 : Enregistrer la commande**

Dans `src-tauri/src/lib.rs`, dans `invoke_handler`, ajouter après
`commands::cancel_window_pick,` :

```rust
            commands::confirm_window_pick,
```

- [ ] **Step 3 : Brancher le clic dans l'overlay**

Dans `src/windows/OverlayWindow.tsx` :

1. Compléter l'import depuis `../lib/tauri` :

```tsx
import {
  cancelWindowPick,
  confirmWindowPick,
  windowTarget,
  type WindowInfo,
} from "../lib/tauri";
```

2. Ajouter le clic gauche sur le conteneur racine (au clic, on ne capture que si
une cible est surlignée) :

```tsx
    <div
      className="fixed inset-0 cursor-crosshair select-none"
      onClick={() => {
        if (target) void confirmWindowPick();
      }}
      onContextMenu={(e) => {
        e.preventDefault();
        void cancelWindowPick();
      }}
    >
```

- [ ] **Step 4 : Ajouter le wrapper `confirmWindowPick`**

Dans `src/lib/tauri.ts`, ajouter à la fin :

```ts
/** Valide la sélection : capture la fenêtre surlignée. */
export function confirmWindowPick(): Promise<void> {
  return invoke<void>("confirm_window_pick");
}
```

- [ ] **Step 5 : Vérifier TS + Rust (WSL puis Windows)**

WSL :

```bash
cd /mnt/c/dev/10_ScreenCapt/SceenCapt_app && npx tsc --noEmit && echo "tsc OK"
```

Windows :

```powershell
cd C:\dev\10_ScreenCapt\SceenCapt_app\src-tauri
cargo test
```

**Attendu** : `tsc OK` et `15 passed`.

- [ ] **Step 6 : Commit**

```bash
git add src-tauri/src/lib.rs src-tauri/src/commands.rs src/windows/OverlayWindow.tsx src/lib/tauri.ts
git -c user.name="DjoAHP" -c user.email="djo@local" commit -m "feat(sp1-F3): capture de fenêtre via PrintWindow vers le flux d'aperçu"
```

---

## Task F4 — déclencheurs : raccourcis multi-modes, carte « Fenêtre », tray

**Files :**
- Modify: `src-tauri/src/hotkeys.rs`
- Modify: `src-tauri/src/commands.rs` (`set_settings`)
- Modify: `src-tauri/src/tray.rs`
- Modify: `src/views/HomeView.tsx`

- [ ] **Step 1 : Généraliser `hotkeys.rs` à plusieurs modes**

Remplacer **intégralement** `src-tauri/src/hotkeys.rs` par :

```rust
//! Raccourcis clavier globaux (jalon D, étendu en E5 puis F4).
//!
//! Un raccourci **par mode** de capture (`screen`, `window` ; `region` au jalon
//! G). L'enregistrement se fait **côté Rust** : aucune capability JS requise et
//! le raccourci est actif même en arrière-plan.

use std::collections::HashMap;
use std::sync::Mutex;

use tauri::{App, AppHandle, Manager};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};

use crate::settings::Settings;

/// Mode de capture associé à un raccourci (clé stable).
pub const MODE_SCREEN: &str = "screen";
pub const MODE_WINDOW: &str = "window";

/// Accélérateur actuellement enregistré **par mode**.
#[derive(Default)]
pub struct ActiveHotkeys(Mutex<HashMap<&'static str, String>>);

/// Enregistre les raccourcis au démarrage (écran + fenêtre).
pub fn init(app: &App) -> tauri::Result<()> {
    app.manage(ActiveHotkeys::default());
    let settings = Settings::load_or_default(app.app_handle());
    apply(app.app_handle(), MODE_SCREEN, &settings.hotkeys.screen);
    apply(app.app_handle(), MODE_WINDOW, &settings.hotkeys.window);
    Ok(())
}

/// (Ré)enregistre le raccourci d'un mode donné.
///
/// Idempotent : si l'accélérateur est déjà actif pour ce mode, on ne fait rien.
/// Sinon on retire l'ancien **du même mode** avant d'installer le nouveau, pour
/// ne jamais laisser deux raccourcis actifs sur un même mode.
pub fn apply(app: &AppHandle, mode: &'static str, accelerator: &str) {
    let state = app.state::<ActiveHotkeys>();
    let mut map = state.0.lock().expect("verrou des raccourcis empoisonné");

    if map.get(mode).map(String::as_str) == Some(accelerator) {
        return;
    }

    let manager = app.global_shortcut();
    if let Some(old) = map.remove(mode) {
        if let Err(e) = manager.unregister(old.as_str()) {
            eprintln!("Ancien raccourci « {old} » non retiré : {e}");
        }
    }

    // Closure **inline** : c'est ce qui permet à Rust d'inférer le type de
    // `event`. Un raccourci déjà pris par une autre application ne doit pas
    // bloquer : on journalise et on continue (le réglage reste enregistré).
    match manager.on_shortcut(accelerator, move |app, _shortcut, event| {
        if event.state != ShortcutState::Pressed {
            return;
        }
        let result = match mode {
            MODE_WINDOW => crate::overlay::show(app),
            _ => crate::commands::capture_screen_and_show(app).map(|_| ()),
        };
        if let Err(e) = result {
            eprintln!("Capture « {mode} » via raccourci impossible : {e}");
        }
    }) {
        Ok(()) => {
            map.insert(mode, accelerator.to_string());
        }
        Err(e) => eprintln!("Raccourci « {accelerator} » non enregistré : {e}"),
    }
}
```

> `mode` est `&'static str`, donc `Copy` : la closure peut la capturer sans
> emprunter `map`. On garde le verrou pendant `on_shortcut` (court).

- [ ] **Step 2 : Appliquer les deux raccourcis dans `set_settings`**

Dans `src-tauri/src/commands.rs`, dans `set_settings`, remplacer :

```rust
    // Applique le raccourci à chaud (pas besoin de relancer l'application).
    crate::hotkeys::apply(&app, &settings.hotkeys.screen);
```

par :

```rust
    // Applique les raccourcis à chaud (pas besoin de relancer l'application).
    crate::hotkeys::apply(&app, crate::hotkeys::MODE_SCREEN, &settings.hotkeys.screen);
    crate::hotkeys::apply(&app, crate::hotkeys::MODE_WINDOW, &settings.hotkeys.window);
```

- [ ] **Step 3 : Activer l'entrée « Fenêtre » du tray**

Dans `src-tauri/src/tray.rs` :

1. Remplacer la création de l'item fenêtre :

```rust
    // Jalons F et G à venir : on désactive pour ne pas promettre un faux résultat.
    let window = MenuItem::with_id(app, ID_WINDOW, "Capturer une fenêtre", false, None::<&str>)?;
```

par :

```rust
    // Jalon F : la capture de fenêtre est active ; la zone (G) reste désactivée.
    let window = MenuItem::with_id(app, ID_WINDOW, "Capturer une fenêtre", true, None::<&str>)?;
```

2. Dans `handle_menu`, ajouter le bras (avant `ID_SCREEN`) :

```rust
        ID_WINDOW => {
            if let Err(e) = crate::overlay::show(app) {
                eprintln!("Ouverture du sélecteur depuis le tray impossible : {e}");
            }
        }
```

- [ ] **Step 4 : Rendre la carte « Fenêtre » active sur l'Accueil**

Dans `src/views/HomeView.tsx` :

1. Ajouter `pickWindow` à l'import depuis `../lib/tauri` :

```tsx
import {
  captureScreen,
  getSettings,
  listRecentCaptures,
  pickWindow,
  type CaptureFile,
  type Settings,
} from "../lib/tauri";
```

2. Remplacer le bouton « Fenêtre » désactivé par :

```tsx
        <button
          type="button"
          onClick={() => void pickWindow().catch((e) => setError(String(e)))}
          className="rounded-[14px] border border-white/12 bg-white/5 p-3.5 text-left transition hover:border-accent/50 hover:bg-accent/10 active:scale-[0.99]"
        >
          <span className="block text-[13px] font-semibold">Fenêtre</span>
          <span className="text-[11px] text-muted">{shortcuts?.window ?? "—"}</span>
        </button>
```

3. (Optionnel) Mettre à jour le commentaire au-dessus de la grille de cartes :
`{/* Cartes de capture. Seule l'Écran fonctionne en SP1. */}` →
`{/* Cartes de capture. Écran et Fenêtre actifs ; Zone au jalon G. */}`.

- [ ] **Step 5 : Vérification de bout en bout (Windows)**

```powershell
cd C:\dev\10_ScreenCapt\SceenCapt_app\src-tauri
cargo test
```

**Attendu** : `15 passed`. Puis :

```powershell
cd C:\dev\10_ScreenCapt\SceenCapt_app
npm run tauri dev
```

Parcours :
1. **Accueil** → carte **Fenêtre** (active) → l'overlay apparaît, un voile assombrit
   l'écran et la fenêtre sous le curseur est **surlignée** avec son titre.
2. Déplacer la souris : la surbrillance suit la fenêtre survolée.
3. **Clic gauche** → aperçu flottant de la **fenêtre capturée** (pas de l'écran) ;
   l'image est dans le presse-papier (« Copié ✓ »).
4. **Enregistrer** → fichier créé dans le dossier configuré, à la bonne taille.
5. Re-tester via le **raccourci** `Ctrl+Shift+2` et via le **tray** → « Capturer
   une fenêtre ».
6. Ouvrir l'overlay puis **Échap** → fermeture sans capture ; **clic droit** →
   idem.
7. Cas limite : survoler le **bureau** (aucune fenêtre) → pas de surbrillance ;
   le clic ne fait rien.

> Si `PrintWindow` renvoie du noir sur une fenêtre accélérée (Chrome/Electron),
> c'est le **repli WGC** qui manque (jalon ultérieur). Le reste doit marcher.

- [ ] **Step 6 : Commit**

```bash
git add src-tauri/src/hotkeys.rs src-tauri/src/commands.rs src-tauri/src/tray.rs src/views/HomeView.tsx
git -c user.name="DjoAHP" -c user.email="djo@local" commit -m "feat(sp1-F4): raccourci, carte et tray pour la capture de fenêtre"
```

---

## Task F5 — finitions et roadmap

**Files :**
- Modify: `src/views/PreferencesView.tsx`
- Modify: `docs/superpowers/plans/2026-11-30-screencapt-sp1-roadmap.md`

- [ ] **Step 1 : Lever la mention « jalon F » dans les Préférences**

Dans `src/views/PreferencesView.tsx`, pour le raccourci **Fenêtre**, remplacer :

```tsx
        <Field label="Raccourci — Fenêtre" hint="actif au jalon F">
```

par :

```tsx
        <Field label="Raccourci — Fenêtre" hint="appliqué immédiatement">
```

- [ ] **Step 2 : Cocher le jalon F dans la roadmap**

Dans `docs/superpowers/plans/2026-11-30-screencapt-sp1-roadmap.md`, remplacer :

```markdown
## Jalon F — Capture de fenêtre

**F1. Sélecteur au survol** : surbrillance de la fenêtre sous le curseur
(`WindowFromPoint`, `DwmGetWindowAttribute`).
- Vérif : la bonne fenêtre est surlignée.

**F2. `capture/window.rs`** : capture de la fenêtre choisie (`PrintWindow`
d'abord, **WGC** ensuite) → même flux que la capture écran.
- Vérif : image de la fenêtre correcte.
```

par :

```markdown
## Jalon F — Capture de fenêtre ✅ (terminé le 2026-12-01)

> Plan détaillé : `docs/superpowers/plans/2026-12-01-screencapt-sp1-jalon-f.md`.
> Écarts assumés : l'overlay couvre le **moniteur sous le curseur** (pas le
> bureau virtuel entier) ; la résolution ignore les fenêtres de **notre propre
> process** puis remonte la chaîne Z-order (l'overlay étant au-dessus du
> curseur) ; `PrintWindow` seul pour l'instant (repli **WGC** à venir).

**F1. Sélecteur au survol** ✅ : fenêtre `overlay` transparente ; surbrillance de
la fenêtre sous le curseur (`WindowFromPoint`, `DwmGetWindowAttribute`).
- Vérif : la bonne fenêtre est surlignée, titre affiché.

**F2. `capture/window.rs`** ✅ : capture de la fenêtre choisie (`PrintWindow`,
`PW_RENDERFULLCONTENT`) → même flux que la capture écran (copie auto → aperçu →
enregistrement).
- Vérif : image de la fenêtre correcte.
```

- [ ] **Step 3 : Vérification finale (WSL puis Windows)**

WSL :

```bash
cd /mnt/c/dev/10_ScreenCapt/SceenCapt_app && npx tsc --noEmit && echo "tsc OK"
```

Windows :

```powershell
cd C:\dev\10_ScreenCapt\SceenCapt_app\src-tauri
cargo test
```

**Attendu** : `tsc OK` et `15 passed`.

Puis le **build de production** (Windows) :

```powershell
cd C:\dev\10_ScreenCapt\SceenCapt_app
npm run build
```

**Attendu** : `tsc` silencieux puis `vite build` → `dist/` (« ✓ built in … »),
sans erreur.

- [ ] **Step 4 : Commit**

```bash
git add src/views/PreferencesView.tsx docs/superpowers/plans/2026-11-30-screencapt-sp1-roadmap.md
git -c user.name="DjoAHP" -c user.email="djo@local" commit -m "docs(sp1-F5): roadmap à jour + libellés des Préférences"
```

---

## Auto-revue du plan

1. **Couverture du périmètre** (F1 sélecteur + F2 capture) :
   - F1 → Tasks F1 (résolution Win32) + F2 (overlay + React + commandes).
   - F2 → Task F1 (fonction `capture_window`) + Task F3 (orchestrateur + commande
     de confirmation + clic).
   - Déclencheurs (roadmap F : « depuis des raccourcis globaux ») → Task F4.
   - Roadmap/vérifs → Task F5.
2. **Cohérence des types** :
   - `WindowInfo` (Rust, `capture::window`) ↔ `WindowInfo` (TS, `lib/tauri`).
   - `to_local` renvoie des coordonnées **logiques locales**, utilisées telles
     quelles par le `style` React de `OverlayWindow`. ✅
   - `overlay::show` / `hide` / `target` sont appelées par `commands.rs`
     (`pick_window`, `cancel_window_pick`, `window_target`, `confirm_window_pick`)
     et par `hotkeys.rs` (`overlay::show`) et `tray.rs` (`overlay::show`). ✅
   - `hotkeys::apply(app, mode, accelerator)` : signature modifiée, mise à jour
     en **uniq** dans `init` (2 appels) et `set_settings` (2 appels). ✅
3. **Points de fragilité signalés** (à valider par la compilation Windows) :
   `PrintWindow`/`PW_RENDERFULLCONTENT`, `GetWindowThreadProcessId` (2e arg
   `Option<*mut u32>`), `GetWindow` (retour `HWND`), `DwmGetWindowAttribute`.
   Aucune API de l'overlay ne dépend du `HWND` Tauri (pas de couplage de types).

---

## Ordre d'implémentation recommandé

F1 → F2 → F3 → F4 → F5. Le **premier parcours visuel complet** a lieu à la
Task F4 Step 5 (une fois les déclencheurs en place).

