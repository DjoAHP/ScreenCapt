# Jalon G — Capture de zone — Plan d'implémentation

> **For agentic workers:** Ce document est le plan détaillé du **jalon G** de SP1.
> Implémenter **tâche par tâche**, en s'arrêtant pour vérification entre les
> tâches. Le code s'édite sous **WSL** ; `cargo`/`npm run build` se lancent sous
> **Windows (PowerShell)**. Il est toutefois possible de lancer le toolchain
> Windows depuis WSL via `/mnt/c/Users/djodj/.cargo/bin/cargo.exe`.

**Goal :** capturer une **zone rectangulaire** : au déclenchement (carte, raccourci
`Ctrl+Shift+3`, tray) l'écran du moniteur sous le curseur est **gelé** et affiché
en plein overlay ; l'utilisateur trace un rectangle au glisser ; au relâchement,
la zone est **recadrée** puis traitée comme les autres captures (copie auto →
aperçu flottant → enregistrement).

**Architecture :** on **réutilise** la fenêtre Tauri `overlay` du jalon F avec un
état à deux modes (`Picker::Window` / `Picker::Region`). La géométrie et le
recadrage vivent dans `capture/region.rs` sous forme de **fonctions pures
testables** ; l'écran gelé est capturé **avant** d'afficher l'overlay (donc
l'overlay n'y figure jamais) et recadré **en mémoire**.

**Tech Stack :** Rust (`windows` GDI déjà en place), Tauri 2, React + Tailwind.

**Hors périmètre (assumé) :** poignées de réglage, loupe/guides magnétiques,
sélection multi-moniteurs, repli WGC.

---

## Structure des fichiers

| Fichier | Rôle | Action |
|---|---|---|
| `src-tauri/src/capture/region.rs` | géométrie pure + recadrage | Créer |
| `src-tauri/src/capture/mod.rs` | exposer `pub mod region;` | Modifier |
| `src-tauri/src/capture/encode.rs` | `save_temp_png` factorisé | Modifier |
| `src-tauri/src/overlay.rs` | état à 2 modes, `show_region`, `region_info`, `confirm_region` | Modifier |
| `src-tauri/src/commands.rs` | `write_temp_png` partagé + commandes zone | Modifier |
| `src-tauri/src/lib.rs` | enregistrer les commandes | Modifier |
| `src-tauri/src/hotkeys.rs` | `MODE_REGION` | Modifier |
| `src-tauri/src/tray.rs` | entrée « Capturer une zone » active | Modifier |
| `src/windows/OverlayWindow.tsx` | aiguillage fenêtre / zone | Modifier |
| `src/windows/WindowPicker.tsx` | sélecteur de fenêtre extrait (F) | Créer |
| `src/windows/RegionPicker.tsx` | sélecteur de zone | Créer |
| `src/lib/tauri.ts` | wrappers typés zone | Modifier |
| `src/views/HomeView.tsx` | carte « Zone » active | Modifier |
| `src/views/PreferencesView.tsx` | libellé raccourci Zone | Modifier |
| `docs/superpowers/plans/2026-11-30-screencapt-sp1-roadmap.md` | cocher le jalon G | Modifier |

> `tauri.conf.json`, `capabilities/default.json`, `index.css` et `main.tsx` **ne
> changent pas** : on réutilise la fenêtre `overlay` (déjà déclarée, déjà routée
> dans `main.tsx`, déjà stylée `.window-overlay`).

---

## Task G1 — `capture/region.rs` : géométrie pure + recadrage

**Files :**
- Create: `src-tauri/src/capture/region.rs`
- Modify: `src-tauri/src/capture/mod.rs`

- [ ] **Step 1 : Écrire le module avec ses tests (TDD)**

Créer `src-tauri/src/capture/region.rs` avec le contenu complet ci-dessous. Les
tests portent sur les deux fonctions **pures** : `normalize_rect` (conversion
logique → physique bornée) et `crop` (recadrage du tampon BGRA).

```rust
//! Sélection de zone (jalon G) : géométrie pure + recadrage.
//!
//! Aucune API système ici : deux fonctions pures, entièrement testables, qui
//! transforment une paire de coins (coordonnées **logiques** de l'overlay) en un
//! rectangle **physique** borné dans l'image, puis recadrent l'image gelée.

use crate::capture::CaptureImage;

/// Taille physique minimale (px) d'une sélection. En dessous, on considère un
/// clic accidentel : la sélection est ignorée.
pub const MIN_SIDE: i32 = 4;

/// Rectangle en pixels entiers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

/// Convertit deux coins **logiques** (CSS px) en un rectangle **physique**
/// (pixels de l'image gelée), borné dans `bounds_w × bounds_h`.
///
/// - le sens du tracé n'importe pas (`min`/`max` des deux coins) ;
/// - `scale` applique la conversion logique → physique (DPI Windows) ;
/// - renvoie `None` si un côté fait moins de `MIN_SIDE` px, ou si la sélection
///   tombe entièrement hors de l'image.
pub fn normalize_rect(
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
    scale: f64,
    bounds_w: i32,
    bounds_h: i32,
) -> Option<Rect> {
    // Ordre indifférent : on prend les bornes des deux coins.
    let (lx, rx) = (x0.min(x1), x0.max(x1));
    let (ty, by) = (y0.min(y1), y0.max(y1));

    // Logique -> physique.
    let px = (lx as f64 * scale).round() as i32;
    let py = (ty as f64 * scale).round() as i32;
    let pw = ((rx - lx) as f64 * scale).round() as i32;
    let ph = ((by - ty) as f64 * scale).round() as i32;

    // Bornage dans l'image.
    let x = px.clamp(0, bounds_w);
    let y = py.clamp(0, bounds_h);
    let width = pw.min(bounds_w - x);
    let height = ph.min(bounds_h - y);

    if width < MIN_SIDE || height < MIN_SIDE {
        return None;
    }
    Some(Rect {
        x,
        y,
        width,
        height,
    })
}

/// Recadre `image` sur `rect` (copie du sous-rectangle BGRA).
///
/// Précondition : `rect` est entièrement dans l'image (garanti par
/// `normalize_rect`).
pub fn crop(image: &CaptureImage, rect: Rect) -> CaptureImage {
    let stride = image.width as usize * 4;
    let row_bytes = rect.width as usize * 4;
    let mut pixels = Vec::with_capacity(row_bytes * rect.height as usize);

    for row in 0..rect.height as usize {
        let start = (rect.y as usize + row) * stride + rect.x as usize * 4;
        pixels.extend_from_slice(&image.pixels[start..start + row_bytes]);
    }

    CaptureImage {
        width: rect.width,
        height: rect.height,
        pixels,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Image de test dont chaque pixel encode ses coordonnées (x, y).
    fn sample(w: i32, h: i32) -> CaptureImage {
        let mut pixels = Vec::with_capacity((w * h * 4) as usize);
        for y in 0..h {
            for x in 0..w {
                pixels.push((x & 0xff) as u8);
                pixels.push((y & 0xff) as u8);
                pixels.push(0);
                pixels.push(255);
            }
        }
        CaptureImage {
            width: w,
            height: h,
            pixels,
        }
    }

    #[test]
    fn draws_in_any_direction() {
        // Tracé de bas-droite vers haut-gauche : même rectangle.
        let a = normalize_rect(120, 80, 20, 10, 1.0, 200, 200).unwrap();
        let b = normalize_rect(20, 10, 120, 80, 1.0, 200, 200).unwrap();
        assert_eq!(a, b);
        assert_eq!(
            a,
            Rect {
                x: 20,
                y: 10,
                width: 100,
                height: 70
            }
        );
    }

    #[test]
    fn applies_the_scale() {
        // 100 px logiques à 150 % → 150 px physiques.
        let r = normalize_rect(10, 10, 110, 60, 1.5, 1920, 1080).unwrap();
        assert_eq!(
            r,
            Rect {
                x: 15,
                y: 15,
                width: 150,
                height: 75
            }
        );
    }

    #[test]
    fn clamps_to_the_image() {
        // Sélection qui dépasse : bornée au bord bas-droit de l'image.
        let r = normalize_rect(1900, 1000, 5000, 5000, 1.0, 1920, 1080).unwrap();
        assert_eq!(r.x, 1900);
        assert_eq!(r.y, 1000);
        assert_eq!(r.width, 20);
        assert_eq!(r.height, 80);
    }

    #[test]
    fn rejects_a_tiny_selection() {
        assert!(normalize_rect(10, 10, 11, 11, 1.0, 200, 200).is_none());
        assert!(normalize_rect(10, 10, 12, 40, 1.0, 200, 200).is_none());
    }

    #[test]
    fn crop_extracts_the_right_region() {
        let img = sample(10, 10);
        let sub = crop(
            &img,
            Rect {
                x: 2,
                y: 3,
                width: 4,
                height: 5,
            },
        );
        assert_eq!(sub.width, 4);
        assert_eq!(sub.height, 5);
        // Premier pixel du sous-rectangle = pixel (2, 3) de l'original.
        assert_eq!(sub.pixels[0], 2);
        assert_eq!(sub.pixels[1], 3);
        // Dernier pixel = (5, 7).
        let last = sub.pixels.len() - 4;
        assert_eq!(sub.pixels[last], 5);
        assert_eq!(sub.pixels[last + 1], 7);
    }
}
```

- [ ] **Step 2 : Déclarer le module**

Dans `src-tauri/src/capture/mod.rs`, ajouter `pub mod region;` à la liste des
modules (ordre alphabétique, après `pub mod monitor;`) :

```rust
pub mod encode;
pub mod monitor;
pub mod region;
pub mod screen;
pub mod window;
```

- [ ] **Step 3 : Compiler et lancer les tests**

Sous **WSL** (toolchain Windows, pas de mélange de binaires Linux) :

```bash
cd /mnt/c/dev/10_ScreenCapt/SceenCapt_app/src-tauri
/mnt/c/Users/djodj/.cargo/bin/cargo.exe test region
```

Attendu : **5 passed** pour `capture::region::tests` (les autres tests ne sont pas
filtrés et ne s'exécutent pas grâce au filtre `region`).

Puis la suite complète :

```bash
/mnt/c/Users/djodj/.cargo/bin/cargo.exe test
```

Attendu : `test result: ok. 20 passed` (15 de F + 5 nouveaux).

- [ ] **Step 4 : Commit**

```bash
cd /mnt/c/dev/10_ScreenCapt/SceenCapt_app
git add src-tauri/src/capture/region.rs src-tauri/src/capture/mod.rs
git commit -m "feat(sp1-G1): capture/region.rs — géométrie pure et recadrage"
```

---

## Task G2 — Backend : `encode::save_temp_png`, overlay à deux modes, commandes

**Files :**
- Modify: `src-tauri/src/capture/encode.rs`
- Modify: `src-tauri/src/overlay.rs`
- Modify: `src-tauri/src/commands.rs`
- Modify: `src-tauri/src/lib.rs`
- Modify: `src-tauri/src/hotkeys.rs` (renommage d'appel uniquement)
- Modify: `src-tauri/src/tray.rs` (renommage d'appel uniquement)

- [ ] **Step 1 : Factoriser l'écriture du PNG temporaire**

Dans `src-tauri/src/capture/encode.rs`, modifier l'en-tête d'imports et ajouter la
fonction `save_temp_png` **après** `save_png` :

```rust
use std::path::{Path, PathBuf};

use crate::capture::CaptureImage;
use crate::error::{AppError, AppResult};
```

```rust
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
```

- [ ] **Step 2 : Réécrire `src-tauri/src/overlay.rs`**

Remplacer **tout** le contenu du fichier par :

```rust
//! Sélecteur de l'overlay : fenêtre de capture (jalon F) **et** de zone (jalon G).
//!
//! Une seule fenêtre Tauri (`overlay`), transparente, sans décorations,
//! au-dessus de tout, dimensionnée sur le **moniteur sous le curseur**. Le mode
//! courant est porté par `PickerState` :
//! - `Picker::Window` : suivre la fenêtre sous le curseur (logique Win32 dans
//!   `capture::window`) ;
//! - `Picker::Region` : afficher l'**écran gelé** et recadrer la sélection
//!   (logique pure dans `capture::region`).

use std::path::PathBuf;
use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager, PhysicalPosition, PhysicalSize};

use crate::capture::encode;
use crate::capture::monitor::{self, MonitorInfo};
use crate::capture::region;
use crate::capture::window::{self, Bounds, WindowInfo};
use crate::capture::{self, CaptureImage};
use crate::error::{AppError, AppResult};

/// Message du verrou empoisonné (un seul point de vérité).
const LOCK_ERR: &str = "verrou du sélecteur empoisonné";

/// Mode courant du sélecteur, figé à l'ouverture.
enum Picker {
    /// Sélection de fenêtre au survol (jalon F).
    Window(MonitorInfo),
    /// Sélection de zone sur un écran gelé (jalon G).
    Region {
        monitor: MonitorInfo,
        image: CaptureImage,
        display: PathBuf,
    },
}

/// État partagé du sélecteur. `None` = overlay fermé.
#[derive(Default)]
pub struct PickerState(Mutex<Option<Picker>>);

/// Informations transmises au front pour afficher la zone gelée.
#[derive(Debug, Clone, Serialize)]
pub struct RegionInfo {
    pub path: String,
    pub width: i32,
    pub height: i32,
    pub scale: f64,
}

/// Coins de la sélection, en pixels **logiques** (CSS) de l'overlay.
#[derive(Debug, Clone, Copy, Deserialize)]
pub struct PickCorners {
    pub x0: i32,
    pub y0: i32,
    pub x1: i32,
    pub y1: i32,
}

/// Ouvre le sélecteur de **fenêtre** (jalon F).
pub fn show_window(app: &AppHandle) -> AppResult<()> {
    let monitor = monitor::under_cursor()?;
    place(app, &monitor, "Sélection de fenêtre")?;

    {
        let state = app.state::<PickerState>();
        *state.0.lock().expect(LOCK_ERR) = Some(Picker::Window(monitor));
    }

    reveal(app)
}

/// Ouvre le sélecteur de **zone** (jalon G).
pub fn show_region(app: &AppHandle) -> AppResult<()> {
    // 1. Geler l'écran **avant** d'afficher l'overlay : il n'y figure donc jamais.
    let (image, monitor) = capture::active_image()?;
    // 2. Écrire un PNG temporaire que la WebView affichera (`convertFileSrc`).
    let display = encode::save_temp_png(&image)?;
    // 3. Positionner/remplir l'overlay, puis armer l'état.
    place(app, &monitor, "Sélection de zone")?;
    {
        let state = app.state::<PickerState>();
        *state.0.lock().expect(LOCK_ERR) = Some(Picker::Region {
            monitor,
            image,
            display,
        });
    }

    reveal(app)
}

/// Ferme l'overlay (les deux modes).
pub fn hide(app: &AppHandle) -> AppResult<()> {
    {
        let state = app.state::<PickerState>();
        *state.0.lock().expect(LOCK_ERR) = None;
    }
    if let Some(window) = app.get_webview_window("overlay") {
        window
            .hide()
            .map_err(|e| AppError::Message(format!("overlay hide : {e}")))?;
    }
    Ok(())
}

/// Fenêtre sous le curseur, en coordonnées **locales logiques** de l'overlay.
///
/// `None` quand l'overlay n'est pas en mode fenêtre, ou qu'aucune fenêtre n'est
/// sélectionnable (bureau, barre des tâches…).
pub fn target(app: &AppHandle) -> AppResult<Option<WindowInfo>> {
    let monitor = {
        // `state` doit vivre dans une locale : le `MutexGuard` emprunte le `State`.
        let state = app.state::<PickerState>();
        let guard = state.0.lock().expect(LOCK_ERR);
        match guard.as_ref() {
            Some(Picker::Window(m)) => Some(m.clone()),
            _ => None,
        }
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

/// Informations du sélecteur de **zone**, ou `None` hors mode zone.
pub fn region_info(app: &AppHandle) -> AppResult<Option<RegionInfo>> {
    let state = app.state::<PickerState>();
    let guard = state.0.lock().expect(LOCK_ERR);

    Ok(match guard.as_ref() {
        Some(Picker::Region {
            monitor,
            image,
            display,
        }) => Some(RegionInfo {
            path: display.to_string_lossy().into_owned(),
            width: image.width,
            height: image.height,
            scale: monitor.scale,
        }),
        _ => None,
    })
}

/// Valide la sélection de zone : recadre l'écran gelé et déroule le flux commun
/// (copie auto → aperçu).
///
/// Une sélection trop petite (< `region::MIN_SIDE`) n'est **pas** une erreur :
/// on ne consomme rien, l'overlay reste ouvert et l'utilisateur réessaie.
pub fn confirm_region(app: &AppHandle, corners: PickCorners) -> AppResult<()> {
    let (monitor, image, rect) = {
        let state = app.state::<PickerState>();
        let mut guard = state.0.lock().expect(LOCK_ERR);

        let (scale, width, height) = match guard.as_ref() {
            Some(Picker::Region { monitor, image, .. }) => {
                (monitor.scale, image.width, image.height)
            }
            _ => return Err(AppError::Message("Aucune sélection de zone en cours.".into())),
        };

        match region::normalize_rect(
            corners.x0,
            corners.y0,
            corners.x1,
            corners.y1,
            scale,
            width,
            height,
        ) {
            Some(rect) => {
                // Sélection valide : on consomme l'état (l'image par `take`).
                let Some(Picker::Region {
                    monitor, image, ..
                }) = guard.take()
                else {
                    return Err(AppError::Message("Sélection de zone perdue.".into()));
                };
                (monitor, image, rect)
            }
            // Trop petit : on ne consomme rien, l'overlay reste ouvert.
            None => return Ok(()),
        }
    };

    // L'overlay n'a plus besoin d'être affiché (l'image est déjà en mémoire).
    hide(app)?;

    let cropped = region::crop(&image, rect);

    if let Err(e) = crate::clipboard::copy_image(&cropped) {
        eprintln!("Copie automatique impossible : {e}");
    }

    let result = crate::commands::write_temp_png(&cropped)?;
    crate::preview::show(app, &result, &monitor)?;
    Ok(())
}

/// Positionne et dimensionne l'overlay sur `monitor`, et fixe son titre.
fn place(app: &AppHandle, monitor: &MonitorInfo, title: &str) -> AppResult<()> {
    let window = app
        .get_webview_window("overlay")
        .ok_or_else(|| AppError::Message("Fenêtre « overlay » introuvable.".into()))?;

    window
        .set_title(title)
        .map_err(|e| AppError::Message(format!("overlay titre : {e}")))?;
    window
        .set_position(PhysicalPosition::new(monitor.x, monitor.y))
        .map_err(|e| AppError::Message(format!("overlay position : {e}")))?;
    window
        .set_size(PhysicalSize::new(
            monitor.width.max(1) as u32,
            monitor.height.max(1) as u32,
        ))
        .map_err(|e| AppError::Message(format!("overlay taille : {e}")))?;
    Ok(())
}

/// Affiche l'overlay et lui donne le focus (pour capter le clavier).
fn reveal(app: &AppHandle) -> AppResult<()> {
    let window = app
        .get_webview_window("overlay")
        .ok_or_else(|| AppError::Message("Fenêtre « overlay » introuvable.".into()))?;
    window
        .show()
        .map_err(|e| AppError::Message(format!("overlay show : {e}")))?;
    window
        .set_focus()
        .map_err(|e| AppError::Message(format!("overlay focus : {e}")))?;
    Ok(())
}
```

- [ ] **Step 3 : Exposer `write_temp_png` et remplacer `overlay::show` par `overlay::show_window`**

Dans `src-tauri/src/commands.rs` :

1. Remplacer l'en-tête de la fonction `write_temp_png` par la version **déléguée**
   et **partagée** (`pub(crate)`), et supprimer l'ancien calcul de nom inline :

```rust
/// Écrit `image` dans un PNG **temporaire horodaté** et renvoie son chemin.
///
/// Le nom unique (nanosecondes) évite que la WebView ne réaffiche une image
/// mise en cache sous le même chemin.
pub(crate) fn write_temp_png(image: &CaptureImage) -> AppResult<CaptureResult> {
    let path = encode::save_temp_png(image)?;
    Ok(CaptureResult {
        path: path.to_string_lossy().into_owned(),
        width: image.width,
        height: image.height,
    })
}
```

2. Dans `pick_window`, remplacer `crate::overlay::show(&app)` par
   `crate::overlay::show_window(&app)` :

```rust
/// Ouvre le sélecteur de fenêtre (carte « Fenêtre », raccourci, tray — jalon F).
#[tauri::command]
pub fn pick_window(app: tauri::AppHandle) -> AppResult<()> {
    crate::overlay::show_window(&app)
}
```

- [ ] **Step 4 : Ajouter les commandes de zone**

Toujours dans `src-tauri/src/commands.rs`, ajouter à la fin du fichier :

```rust
/// Ouvre le sélecteur de zone (carte « Zone », raccourci, tray — jalon G).
#[tauri::command]
pub fn pick_region(app: tauri::AppHandle) -> AppResult<()> {
    crate::overlay::show_region(&app)
}

/// Infos de l'écran gelé pour l'overlay, ou `null` hors mode zone.
#[tauri::command]
pub fn region_info(
    app: tauri::AppHandle,
) -> AppResult<Option<crate::overlay::RegionInfo>> {
    crate::overlay::region_info(&app)
}

/// Valide la sélection de zone (coins logiques) : recadre et affiche l'aperçu.
#[tauri::command]
pub fn confirm_region(
    app: tauri::AppHandle,
    corners: crate::overlay::PickCorners,
) -> AppResult<()> {
    crate::overlay::confirm_region(&app, corners)
}
```

- [ ] **Step 5 : Renommer les appels dans `hotkeys.rs` et `tray.rs`**

Dans `src-tauri/src/hotkeys.rs`, ligne du `match mode` :

```rust
        let result = match mode {
            MODE_WINDOW => crate::overlay::show_window(app),
            _ => crate::commands::capture_screen_and_show(app).map(|_| ()),
        };
```

Dans `src-tauri/src/tray.rs`, gestionnaire de menu :

```rust
        ID_WINDOW => {
            if let Err(e) = crate::overlay::show_window(app) {
                eprintln!("Ouverture du sélecteur depuis le tray impossible : {e}");
            }
        }
```

- [ ] **Step 6 : Enregistrer les commandes**

Dans `src-tauri/src/lib.rs`, dans `invoke_handler`, **après**
`commands::confirm_window_pick,`, ajouter :

```rust
            commands::pick_region,
            commands::region_info,
            commands::confirm_region,
```

- [ ] **Step 7 : Compiler, tests et vérification**

```bash
cd /mnt/c/dev/10_ScreenCapt/SceenCapt_app/src-tauri
/mnt/c/Users/djodj/.cargo/bin/cargo.exe test
```

Attendu : **20 passed** (aucune régression ; pas de nouveau test).

Un `cargo check` implicite a lieu ; attendre `Finished` sans erreur ni warning
bloquant.

- [ ] **Step 8 : Commit**

```bash
cd /mnt/c/dev/10_ScreenCapt/SceenCapt_app
git add src-tauri/src/capture/encode.rs src-tauri/src/overlay.rs src-tauri/src/commands.rs src-tauri/src/lib.rs src-tauri/src/hotkeys.rs src-tauri/src/tray.rs
git commit -m "feat(sp1-G2): overlay à deux modes + écran gelé et recadrage (backend)"
```

---

## Task G3 — Frontend : sélecteur de zone, aiguillage et carte « Zone »

**Files :**
- Create: `src/windows/RegionPicker.tsx`
- Create: `src/windows/WindowPicker.tsx`
- Modify: `src/windows/OverlayWindow.tsx`
- Modify: `src/lib/tauri.ts`
- Modify: `src/views/HomeView.tsx`
- Modify: `src/views/PreferencesView.tsx`
- Modify: `src-tauri/src/commands.rs` (renommage `cancel_window_pick` → `cancel_pick`)
- Modify: `src-tauri/src/lib.rs` (idem, dans `invoke_handler`)

- [ ] **Step 1 : Extraire le sélecteur de fenêtre**

Créer `src/windows/WindowPicker.tsx` avec l'ancien contenu de
`OverlayWindow.tsx`, en remplaçant l'import `cancelWindowPick` par `cancelPick` :

```tsx
// Sélecteur de fenêtre (jalon F) : overlay transparent plein moniteur.
//
// Le backend résout la fenêtre sous le curseur et renvoie son rectangle en
// pixels LOGIQUES locaux (déjà convertis) ; on l'interroge à intervalle court.
// Un `box-shadow` énorme assombrit tout SAUF le rectangle ciblé.
import { useEffect, useState } from "react";
import {
  cancelPick,
  confirmWindowPick,
  windowTarget,
  type WindowInfo,
} from "../lib/tauri";

/** Fréquence d'interrogation (ms) : ~22 Hz, fluide et peu coûteux. */
const POLL_MS = 45;

export default function WindowPicker() {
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
      if (e.key === "Escape") void cancelPick();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

  return (
    <div
      className="fixed inset-0 cursor-crosshair select-none"
      onClick={() => {
        if (target) void confirmWindowPick();
      }}
      onContextMenu={(e) => {
        e.preventDefault();
        void cancelPick();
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

- [ ] **Step 2 : Créer le sélecteur de zone**

Créer `src/windows/RegionPicker.tsx` :

```tsx
// Sélecteur de zone (jalon G) : l'écran gelé en fond, un rectangle au glisser.
//
// Le backend a capturé le moniteur AVANT d'afficher cet overlay : on affiche
// donc une image figée plein cadre et on ne fait que dessiner la sélection.
// Les coordonnées manipulées ici sont LOGIQUES (CSS) ; la conversion vers les
// pixels physiques de l'image est faite côté Rust (`region::normalize_rect`).
import { useEffect, useState } from "react";
import { convertFileSrc } from "@tauri-apps/api/core";
import { cancelPick, confirmRegion, type RegionInfo } from "../lib/tauri";

/** Rectangle en pixels logiques (CSS) de l'overlay. */
interface Box {
  x: number;
  y: number;
  width: number;
  height: number;
}

/** Taille physique minimale — doit rester cohérente avec `region::MIN_SIDE`. */
const MIN_SIDE = 4;

/** Rectangle normalisé à partir de deux points (ordre indifférent). */
function normalize(a: { x: number; y: number }, b: { x: number; y: number }): Box {
  return {
    x: Math.min(a.x, b.x),
    y: Math.min(a.y, b.y),
    width: Math.abs(b.x - a.x),
    height: Math.abs(b.y - a.y),
  };
}

export default function RegionPicker({ info }: { info: RegionInfo }) {
  const [start, setStart] = useState<{ x: number; y: number } | null>(null);
  const [box, setBox] = useState<Box | null>(null);

  // `Échap` annule.
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") void cancelPick();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

  function onMouseDown(e: React.MouseEvent) {
    if (e.button !== 0) return;
    const p = { x: e.clientX, y: e.clientY };
    setStart(p);
    setBox({ x: p.x, y: p.y, width: 0, height: 0 });
  }

  function onMouseMove(e: React.MouseEvent) {
    if (!start) return;
    setBox(normalize(start, { x: e.clientX, y: e.clientY }));
  }

  function onMouseUp(e: React.MouseEvent) {
    if (!start || e.button !== 0) return;
    const b = normalize(start, { x: e.clientX, y: e.clientY });
    const end = { x: e.clientX, y: e.clientY };
    setStart(null);
    setBox(null);

    // Trop petit (px physiques) : clic accidentel, on laisse l'overlay ouvert.
    if (b.width * info.scale < MIN_SIDE || b.height * info.scale < MIN_SIDE) return;

    void confirmRegion({ x0: start.x, y0: start.y, x1: end.x, y1: end.y });
  }

  const dims =
    box && box.width > 0 && box.height > 0
      ? `${Math.round(box.width * info.scale)} × ${Math.round(box.height * info.scale)} px`
      : "";

  return (
    <div
      className="fixed inset-0 cursor-crosshair select-none"
      onMouseDown={onMouseDown}
      onMouseMove={onMouseMove}
      onMouseUp={onMouseUp}
      onContextMenu={(e) => {
        e.preventDefault();
        void cancelPick();
      }}
    >
      <img
        src={convertFileSrc(info.path)}
        alt=""
        draggable={false}
        className="pointer-events-none absolute inset-0 h-full w-full object-fill"
      />

      {box && box.width > 0 && box.height > 0 ? (
        <div
          className="pointer-events-none absolute rounded-[3px] outline-2 outline-accent"
          style={{
            left: box.x,
            top: box.y,
            width: box.width,
            height: box.height,
            boxShadow: "0 0 0 9999px rgba(0, 0, 0, 0.45)",
          }}
        >
          {dims && (
            <span className="absolute -top-7 left-0 rounded-md bg-accent px-2 py-0.5 text-[12px] font-semibold text-canvas">
              {dims}
            </span>
          )}
        </div>
      ) : (
        <div className="pointer-events-none absolute inset-0 bg-black/35" />
      )}
    </div>
  );
}
```

- [ ] **Step 3 : Faire de `OverlayWindow` un aiguillage**

Remplacer **tout** le contenu de `src/windows/OverlayWindow.tsx` par :

```tsx
// Fenêtre `overlay` : aiguille vers le sélecteur adapté au mode courant.
//
// Le backend décide du mode : `region_info` renvoie les infos de l'écran gelé
// quand on est en **zone**, et `null` en **fenêtre** (jalon F).
import { useEffect, useState } from "react";
import { regionInfo, type RegionInfo } from "../lib/tauri";
import RegionPicker from "./RegionPicker";
import WindowPicker from "./WindowPicker";

export default function OverlayWindow() {
  const [info, setInfo] = useState<RegionInfo | null>(null);
  const [ready, setReady] = useState(false);

  useEffect(() => {
    regionInfo()
      .then((i) => setInfo(i))
      .catch(() => setInfo(null))
      .finally(() => setReady(true));
  }, []);

  if (!ready) return null;
  return info ? <RegionPicker info={info} /> : <WindowPicker />;
}
```

- [ ] **Step 4 : Typage front des commandes zone**

Dans `src/lib/tauri.ts`, **remplacer** la fonction `cancelWindowPick` par
`cancelPick`, et **ajouter** les types et fonctions de zone :

```ts
/** Annule la sélection en cours (Échap ou clic droit), quel que soit le mode. */
export function cancelPick(): Promise<void> {
  return invoke<void>("cancel_pick");
}
```

```ts
/** Infos du sélecteur de zone (miroir de `overlay::RegionInfo`). */
export interface RegionInfo {
  path: string;
  width: number;
  height: number;
  scale: number;
}

/** Coins d'une sélection de zone, en pixels LOGIQUES (CSS) de l'overlay. */
export interface PickCorners {
  x0: number;
  y0: number;
  x1: number;
  y1: number;
}

/** Ouvre le sélecteur de zone (écran gelé). */
export function pickRegion(): Promise<void> {
  return invoke<void>("pick_region");
}

/** Infos de la zone gelée, ou `null` si l'overlay n'est pas en mode zone. */
export function regionInfo(): Promise<RegionInfo | null> {
  return invoke<RegionInfo | null>("region_info");
}

/** Valide la sélection de zone (coins logiques). */
export function confirmRegion(corners: PickCorners): Promise<void> {
  return invoke<void>("confirm_region", { corners });
}
```

- [ ] **Step 5 : Renommer la commande côté Rust**

Dans `src-tauri/src/commands.rs`, remplacer la commande `cancel_window_pick` par :

```rust
/// Annule la sélection en cours (Échap ou clic droit), quel que soit le mode.
#[tauri::command]
pub fn cancel_pick(app: tauri::AppHandle) -> AppResult<()> {
    crate::overlay::hide(&app)
}
```

Dans `src-tauri/src/lib.rs`, remplacer `commands::cancel_window_pick,` par
`commands::cancel_pick,`.

- [ ] **Step 6 : Activer la carte « Zone » de l'accueil**

Dans `src/views/HomeView.tsx` :

1. ajouter `pickRegion` à l'import depuis `../lib/tauri` :

```tsx
import {
  captureScreen,
  getSettings,
  listRecentCaptures,
  pickRegion,
  pickWindow,
  type CaptureFile,
  type Settings,
} from "../lib/tauri";
```

2. remplacer la carte « Zone » désactivée par :

```tsx
        <button
          type="button"
          onClick={() => void pickRegion().catch((e) => setError(String(e)))}
          className="rounded-[14px] border border-white/12 bg-white/5 p-3.5 text-left transition hover:border-accent/50 hover:bg-accent/10 active:scale-[0.99]"
        >
          <span className="block text-[13px] font-semibold">Zone</span>
          <span className="text-[11px] text-muted">{shortcuts?.region ?? "—"}</span>
        </button>
```

3. mettre à jour le commentaire au-dessus de la grille :

```tsx
      {/* Cartes de capture. Écran, Fenêtre et Zone actifs en SP1. */}
```

- [ ] **Step 7 : Libellé du raccourci Zone dans les Préférences**

Dans `src/views/PreferencesView.tsx`, remplacer le libellé :

```tsx
        <Field label="Raccourci — Zone" hint="appliqué immédiatement">
```

- [ ] **Step 8 : Vérifier**

Sous **WSL** :

```bash
cd /mnt/c/dev/10_ScreenCapt/SceenCapt_app
npx tsc --noEmit && echo "tsc OK"
```

Attendu : `tsc OK` (aucune erreur).

Sous **WSL** aussi (toolchain Windows) :

```bash
cd /mnt/c/dev/10_ScreenCapt/SceenCapt_app/src-tauri
/mnt/c/Users/djodj/.cargo/bin/cargo.exe test
```

Attendu : **20 passed**.

- [ ] **Step 9 : Commit**

```bash
cd /mnt/c/dev/10_ScreenCapt/SceenCapt_app
git add src/windows/RegionPicker.tsx src/windows/WindowPicker.tsx src/windows/OverlayWindow.tsx src/lib/tauri.ts src/views/HomeView.tsx src/views/PreferencesView.tsx src-tauri/src/commands.rs src-tauri/src/lib.rs
git commit -m "feat(sp1-G3): sélecteur de zone (frontend) + carte Zone active"
```

---

## Task G4 — Déclencheurs : raccourci, tray, roadmap

**Files :**
- Modify: `src-tauri/src/hotkeys.rs`
- Modify: `src-tauri/src/tray.rs`
- Modify: `src-tauri/src/commands.rs` (`set_settings`)
- Modify: `docs/superpowers/plans/2026-11-30-screencapt-sp1-roadmap.md`

- [ ] **Step 1 : Enregistrer le raccourci de zone**

Dans `src-tauri/src/hotkeys.rs` :

1. ajouter la constante de mode (après `MODE_WINDOW`) :

```rust
pub const MODE_SCREEN: &str = "screen";
pub const MODE_WINDOW: &str = "window";
pub const MODE_REGION: &str = "region";
```

2. enregistrer le 3ᵉ mode dans `init` :

```rust
    apply(app.app_handle(), MODE_SCREEN, &settings.hotkeys.screen);
    apply(app.app_handle(), MODE_WINDOW, &settings.hotkeys.window);
    apply(app.app_handle(), MODE_REGION, &settings.hotkeys.region);
```

3. router le mode dans la closure :

```rust
        let result = match mode {
            MODE_WINDOW => crate::overlay::show_window(app),
            MODE_REGION => crate::overlay::show_region(app),
            _ => crate::commands::capture_screen_and_show(app).map(|_| ()),
        };
```

- [ ] **Step 2 : Appliquer les trois raccourcis à chaud depuis les Préférences**

Dans `src-tauri/src/commands.rs`, dans `set_settings`, remplacer les deux appels
par trois :

```rust
    // Applique les raccourcis à chaud (pas besoin de relancer l'application).
    crate::hotkeys::apply(&app, crate::hotkeys::MODE_SCREEN, &settings.hotkeys.screen);
    crate::hotkeys::apply(&app, crate::hotkeys::MODE_WINDOW, &settings.hotkeys.window);
    crate::hotkeys::apply(&app, crate::hotkeys::MODE_REGION, &settings.hotkeys.region);
```

- [ ] **Step 3 : Activer l'entrée « Capturer une zone » du tray**

Dans `src-tauri/src/tray.rs` :

1. activer l'entrée et ajuster le commentaire :

```rust
    // Jalons F et G : fenêtre et zone actives.
    let window = MenuItem::with_id(app, ID_WINDOW, "Capturer une fenêtre", true, None::<&str>)?;
    let region = MenuItem::with_id(app, ID_REGION, "Capturer une zone", true, None::<&str>)?;
```

2. ajouter le cas dans `handle_menu` (après `ID_WINDOW`) :

```rust
        ID_REGION => {
            if let Err(e) = crate::overlay::show_region(app) {
                eprintln!("Ouverture du sélecteur de zone depuis le tray impossible : {e}");
            }
        }
```

- [ ] **Step 4 : Cocher le jalon G dans la roadmap**

Dans `docs/superpowers/plans/2026-11-30-screencapt-sp1-roadmap.md`, remplacer la
section du jalon G par :

```markdown
## Jalon G — Capture de zone (overlay gelé) ✅ (terminé le 2026-12-01)

> Plan détaillé : `docs/superpowers/plans/2026-12-01-screencapt-sp1-jalon-g.md`.
> Écarts assumés : glisser-sélection **simple** (pas de poignées ni de loupe) ;
> l'overlay **réutilise** la fenêtre du jalon F (mode porté par `PickerState`) ;
> l'écran gelé est capturé **avant** l'affichage de l'overlay.

**G1. Écran gelé** ✅ : capture du moniteur sous le curseur, affichée en fond de
l'overlay (`RegionPicker`).
- Vérif : l'image figée couvre le moniteur.

**G2. Sélection** ✅ : tracé au glisser, étiquette de dimensions, `Échap`/clic
droit pour annuler.
- Vérif : sélection fluide et précise (DPI correct).

**G3. Recadrage + flux** ✅ : `region::crop` → copie auto → aperçu.
- Vérif : la zone capturée correspond à la sélection.
```

- [ ] **Step 5 : Vérifier**

Sous **WSL** :

```bash
cd /mnt/c/dev/10_ScreenCapt/SceenCapt_app/src-tauri
/mnt/c/Users/djodj/.cargo/bin/cargo.exe test
```

Attendu : **20 passed**.

Puis sous **Windows (PowerShell)** — parcours visuel complet :

```powershell
cd C:\dev\10_ScreenCapt\SceenCapt_app
npm run tauri dev
```

1. **Accueil** → carte **Zone** → l'écran se fige (image du moniteur).
2. Glisser pour tracer un rectangle : l'extérieur s'assombrit, l'étiquette
   « W × H px » suit le curseur.
3. Relâcher → aperçu de la **zone** (« Copié ✓ ») → **Enregistrer**.
4. Refaire via le raccourci `Ctrl+Shift+3` et via **tray → Capturer une zone**.
5. `Échap` et clic droit → fermeture sans capture.
6. Cliquer sans glisser → l'overlay reste ouvert (rien n'est capturé).
7. Écran à **150 %** (DPI) → la zone capturée correspond exactement à la sélection.

Build de production :

```powershell
npm run build
```

Attendu : `tsc` silencieux + `vite build` → `dist/` (`✓ built in …`).

- [ ] **Step 6 : Commit**

```bash
cd /mnt/c/dev/10_ScreenCapt/SceenCapt_app
git add src-tauri/src/hotkeys.rs src-tauri/src/commands.rs src-tauri/src/tray.rs docs/superpowers/plans/2026-11-30-screencapt-sp1-roadmap.md
git commit -m "feat(sp1-G4): déclencheurs zone (raccourci, tray) + roadmap"
```

---

## Auto-revue du plan

- **Couverture de la spec :** §3.1 état à deux modes → G2 ; §3.2 aiguillage front
  → G3 ; §4.1 `region.rs` → G1 ; §4.2 `save_temp_png` → G2 ; §4.3 `show_region` /
  `region_info` / `confirm_region` → G2 ; §4.4 commandes → G2/G3 ; §4.5
  déclencheurs → G4 ; §5 frontend → G3 ; §6 cas limites (seuil, annulation,
  bornage) → G1/G2/G3 ; §7 tests → G1 + G4.
- **Cohérence des types :** `RegionInfo { path, width, height, scale }`,
  `PickCorners { x0, y0, x1, y1 }` et `confirmRegion(corners)` sont identiques
  des deux côtés (Rust/TS). `MIN_SIDE = 4` est défini dans `region.rs` et
  dupliqué comme constante TS avec un commentaire de synchronisation.
- **Pas de placeholder :** chaque étape qui modifie du code contient le code
  exact ; les commandes et sorties attendues sont fournies.
- **Ordre :** G1 (pur, sans dépendance) → G2 (backend) → G3 (frontend) → G4
  (déclencheurs). Chaque tâche laisse le projet compilable (`cargo test`).
