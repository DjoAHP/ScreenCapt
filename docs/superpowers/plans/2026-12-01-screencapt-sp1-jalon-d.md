# Jalon D — Aperçu flottant & raccourci global — Plan d'implémentation

> **For agentic workers:** étapes en cases à cocher (`- [ ]`). Implémenter
> **une tâche à la fois**, valider, puis commiter. Environnement : **code sous
> WSL**, **build / `tauri dev` / `cargo test` sous Windows (PowerShell)**.

**Goal :** donner à ScreenCapt son flux complet de bout en bout :
**capture du moniteur actif → copie automatique → aperçu flottant → enregistrement**,
déclenchable aussi bien depuis la fenêtre principale, le tray, que par un
**raccourci global**.

**Architecture :** on ajoute une **deuxième fenêtre Tauri** (`preview`) qui vit
cachée au démarrage. Le backend Rust capture, encode un PNG temporaire, copie
l'image dans le presse-papier, **calcule la position** de l'aperçu (géométrie
pure, testable) puis **émet `capture-completed`** vers la fenêtre `preview` et
l'affiche. Le front route sur le **label** de la fenêtre (`main` vs `preview`).
Le raccourci global est enregistré **côté Rust** via `tauri-plugin-global-shortcut`
(aucune capability JS requise).

**Tech stack :** Tauri 2.13, React 19, `tauri-plugin-global-shortcut` 2.4,
`@tauri-apps/api` (core, event, window), API `WebviewWindow` (`set_position`,
`show`, `hide`, `set_focus`, `outer_size`, `set_content_protected`).

**Prérequis à vérifier (PowerShell) :** `rustc --version` → **≥ 1.94** ; si
`cargo test` se plaint de `../dist` manquant, lancer `npm run build` **une fois**.

**Hors périmètre de ce jalon :** capture **fenêtre** (F) et **zone** (G),
**éditeur d'annotation** (SP2), **épinglage** (SP4), **conversion** JPEG/WebP et
**noms de fichier modèles** (E1), **formulaire de préférences** (E2/E3), et la
**barre flottante des modes** (jalon dédié ultérieur). Les boutons *Annoter* et
*Épingler* sont présents mais **désactivés** (placeholders assumés).

---

## Décisions de conception

| Sujet | Décision | Raison |
|---|---|---|
| Fenêtre `preview` | Déclarée dans `tauri.conf.json`, `visible:false`, `decorations:false`, `transparent:true`, `alwaysOnTop`, `skipTaskbar`, `focus:false` | Créée (et donc « écoutante ») dès le démarrage → pas de course avec l'événement ; invisible tant qu'aucune capture |
| Routage front | Un **seul** `index.html`, routage sur `getCurrentWindow().label` dans `main.tsx` | Évite un second point d'entrée Vite ; `convertFileSrc` déjà en place |
| Placement | Fonction **pure** `preview::placement(capture, monitor, w, h)` | Juste sous la zone capturée, remonté + borné si hors écran ; **testable sans WebView** |
| Communication Rust → aperçu | `app.emit_to("preview", CAPTURE_COMPLETED, result)` puis `show()` | Contrat unique (Phase 3.1 §B) ; on transmet un **chemin**, jamais des pixels en base64 |
| Fermeture de l'aperçu | Auto **~6 s** + `Échap` + bouton **Fermer** ; minuteur **front** (pause au survol) via la commande `hide_preview` | Les timers d'UI vivent côté front ; pas de capability `window` supplémentaire |
| Exclusion des captures | `WebviewWindow::set_content_protected(true)` (→ `WDA_EXCLUDEFROMCAPTURE` côté tao) | Évite l'appel Win32 brut ; méthode confirmée présente en **tauri 2.13** |
| « Capturer l'écran » | Capture le **moniteur sous le curseur** (`monitor::under_cursor()`) | Décision Phase 1 §2 « moniteur actif » |
| Enregistrer (aperçu) | Commande `save_capture` : **copie** le PNG temporaire dans `save_dir` sous `ScreenCapt-<ts>.png` | Vertueux et suffisant ; conversion de format + nommage modèle = **jalon E1** |
| Raccourci global | `tauri-plugin-global-shortcut`, enregistré au `setup` depuis `settings.hotkeys.screen` (`Ctrl+Shift+1`) | Seulement l'écran ; fenêtre/zone branchés en F/G |

---

## Structure des fichiers

| Fichier | Action | Tâche |
|---|---|---|
| `src-tauri/src/capture/mod.rs` | Modifier : ajouter `active_image()` | D1 |
| `src-tauri/src/commands.rs` | Modifier : renommage + flux + `hide_preview` + `save_capture` | D1–D3 |
| `src-tauri/src/tray.rs` | Modifier : « Capturer l'écran » passe par le flux d'aperçu | D1, D2 |
| `src/lib/tauri.ts` | Modifier : `captureScreen`/`copyScreen`/`hidePreview`/`saveCapture` | D1, D3 |
| `src/App.tsx` | Modifier : noms de commandes | D1 |
| `src-tauri/tauri.conf.json` | Modifier : déclarer la fenêtre `preview` | D2 |
| `src-tauri/capabilities/default.json` | Modifier : ajouter `"preview"` à `windows` | D2 |
| `src-tauri/src/preview.rs` | **Créer** : `Rect`, `placement`, `show` | D2 |
| `src/windows/PreviewWindow.tsx` | **Créer** : carte d'aperçu + actions | D2, D3 |
| `src/main.tsx` | Modifier : routage `main` / `preview` | D2 |
| `src/index.css` | Modifier : fond transparent pour la fenêtre d'aperçu | D2 |
| `src-tauri/src/settings.rs` | Modifier : `Settings::load_or_default` | D4 |
| `src-tauri/src/hotkeys.rs` | **Créer** : raccourci global écran | D4 |
| `src-tauri/Cargo.toml` | Modifier : `tauri-plugin-global-shortcut` | D4 |
| `src-tauri/src/lib.rs` | Modifier : modules, plugin, `invoke_handler`, `setup` | D1–D4 |

**Non modifié volontairement :** `src-tauri/src/events.rs` (les constantes
`CAPTURE_COMPLETED`… existent déjà).

---

## Task D1 — Capture du moniteur actif + renommage des commandes

Aligne le code sur la spec (« écran complet » = **moniteur du curseur**) et
prépare le contrat `capture_screen` / `copy_screen` (§B de la Phase 3.1).

**Files :**
- Modify: `src-tauri/src/capture/mod.rs`
- Modify: `src-tauri/src/commands.rs`
- Modify: `src-tauri/src/tray.rs`
- Modify: `src-tauri/src/lib.rs`
- Modify: `src/lib/tauri.ts`
- Modify: `src/App.tsx`

### Étape 1 : Ajouter `active_image()` au service de capture

Dans `src-tauri/src/capture/mod.rs`, sous les `pub mod …` et après le bloc
`use crate::error::AppResult;`, ajouter :

```rust
use crate::capture::monitor::{self, MonitorInfo};
use crate::capture::screen::GdiCapturer;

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
```

### Étape 2 : Renommer et recâbler les commandes

Dans `src-tauri/src/commands.rs` :

1. Remplacer l'en-tête d'imports par :

```rust
use serde::Serialize;
use tauri::Manager;

use crate::capture::monitor::{self, MonitorInfo};
use crate::capture::{self, encode, CaptureImage};
use crate::error::AppResult;
```

2. Remplacer le bloc `capture_primary_screen` / `capture_primary_and_copy` /
   `copy_primary_screen` / `capture_primary_image` par :

```rust
/// Écrit `image` dans un PNG **temporaire horodaté** et renvoie son chemin.
///
/// Le nom unique (nanosecondes) évite que la WebView ne réaffiche une image
/// mise en cache sous le même chemin.
fn write_temp_png(image: &CaptureImage) -> AppResult<CaptureResult> {
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let path = std::env::temp_dir().join(format!("screencapt-{stamp}.png"));
    encode::save_png(image, &path)?;

    Ok(CaptureResult {
        path: path.to_string_lossy().into_owned(),
        width: image.width,
        height: image.height,
    })
}

/// Capture le moniteur actif et enregistre le résultat dans un PNG temporaire.
#[tauri::command]
pub fn capture_screen() -> AppResult<CaptureResult> {
    let (image, _monitor) = capture::active_image()?;
    write_temp_png(&image)
}

/// Capture le moniteur actif ET copie l'image dans le presse-papier.
/// Réutilisé par la commande front ET par le menu du tray.
pub fn capture_active_and_copy() -> AppResult<(i32, i32)> {
    let (image, _monitor) = capture::active_image()?;
    let (w, h) = (image.width, image.height);
    crate::clipboard::copy_image(&image)?;
    Ok((w, h))
}

/// Commande front : capture le moniteur actif et copie dans le presse-papier.
#[tauri::command]
pub fn copy_screen() -> AppResult<(i32, i32)> {
    capture_active_and_copy()
}
```

> `capture_screen` sera transformé en **flux d'aperçu** à la tâche D2 (signature
> `(app: AppHandle)`).

3. Mettre à jour `CaptureResult` pour le rendre clônable (nécessaire pour
   `emit`, tâche D2) :

```rust
#[derive(Debug, Clone, Serialize)]
pub struct CaptureResult {
```

### Étape 3 : Adapter le tray

Dans `src-tauri/src/tray.rs`, dans `handle_menu`, remplacer l'appel :

```rust
        ID_SCREEN => {
            if let Err(e) = crate::commands::capture_active_and_copy() {
                eprintln!("Capture depuis le tray impossible : {e}");
            }
        }
```

### Étape 4 : Mettre à jour la composition

Dans `src-tauri/src/lib.rs`, dans `invoke_handler`, renommer les deux entrées :

```rust
            commands::capture_screen,
            commands::copy_screen,
```

### Étape 5 : Suivre le renommage côté front

Dans `src/lib/tauri.ts`, remplacer les deux wrappers :

```ts
/** Capture le moniteur actif et renvoie le chemin du PNG temporaire. */
export function captureScreen(): Promise<CaptureResult> {
  return invoke<CaptureResult>("capture_screen");
}

/** Capture le moniteur actif et copie l'image dans le presse-papier. */
export function copyScreen(): Promise<[number, number]> {
  return invoke<[number, number]>("copy_screen");
}
```

Dans `src/App.tsx` : remplacer les imports `capturePrimaryScreen` /
`copyPrimaryScreen` par `captureScreen` / `copyScreen`, et les appels dans
`captureScreen()` / `copyScreen()` (les noms de fonctions locales peuvent
rester). Mettre à jour le libellé du bouton :

```tsx
          Capturer l'écran (moniteur actif)
```

### Étape 6 : Vérifier (PowerShell)

```powershell
cd C:\dev\10_ScreenCapt\SceenCapt_app
npx tsc --noEmit
cd src-tauri
cargo build
```

Attendu : `tsc` silencieux ; `cargo build` réussit.

### Étape 7 : Vérifier le comportement (PowerShell)

```powershell
cd C:\dev\10_ScreenCapt\SceenCapt_app
npm run tauri dev
```

1. Placer le curseur sur l'écran **principal** → cliquer *Capturer l'écran* :
   l'image affichée correspond au moniteur **sous le curseur**.
2. Déplacer le curseur sur un **second écran** (si disponible), recliquer : la
   capture change de moniteur.
3. *Capturer & copier* → coller dans Paint (Ctrl+V) : l'image s'insère.

### Étape 8 : Commit

```bash
git add src-tauri/src/capture/mod.rs src-tauri/src/commands.rs \
        src-tauri/src/tray.rs src-tauri/src/lib.rs src/lib/tauri.ts src/App.tsx
git -c user.name="DjoAHP" -c user.email="djo@local" \
  commit -m "refactor(sp1-D1): capture du moniteur actif + renommage capture_screen/copy_screen"
```

---

## Task D2 — Fenêtre `preview` + flux d'aperçu (affichage, copie auto, fermeture)

**Files :**
- Modify: `src-tauri/tauri.conf.json`
- Modify: `src-tauri/capabilities/default.json`
- Create: `src-tauri/src/preview.rs`
- Modify: `src-tauri/src/commands.rs`
- Modify: `src-tauri/src/tray.rs`
- Modify: `src-tauri/src/lib.rs`
- Create: `src/windows/PreviewWindow.tsx`
- Modify: `src/main.tsx`
- Modify: `src/index.css`
- Modify: `src/lib/tauri.ts`

### Étape 1 : Déclarer la fenêtre `preview`

Dans `src-tauri/tauri.conf.json`, `app.windows`, ajouter un second élément après
la fenêtre `main` :

```json
      {
        "label": "preview",
        "title": "Aperçu",
        "width": 380,
        "height": 320,
        "resizable": false,
        "decorations": false,
        "transparent": true,
        "shadow": false,
        "alwaysOnTop": true,
        "skipTaskbar": true,
        "focus": false,
        "visible": false,
        "center": false
      }
```

Dans `src-tauri/capabilities/default.json`, autoriser la fenêtre d'aperçu :

```json
  "windows": ["main", "preview"],
```

> ℹ️ Aucune **permission** supplémentaire n'est nécessaire : `core:default`
> couvre `core:event:default` (le `listen`), et `getCurrentWindow().label` est
> fourni sans IPC. L'affichage/le masquage sont pilotés **depuis Rust**.

### Étape 2 : Écrire le module `preview.rs`

Créer `src-tauri/src/preview.rs` :

```rust
//! Fenêtre d'aperçu flottant (jalon D).
//!
//! Deux responsabilités :
//! - calculer la **position** de l'aperçu (géométrie pure, testable) ;
//! - **afficher** la fenêtre `preview` en lui transmettant l'image via
//!   l'événement `capture-completed`.

use tauri::{AppHandle, Emitter, Manager, PhysicalPosition};

use crate::capture::monitor::MonitorInfo;
use crate::commands::CaptureResult;
use crate::error::{AppError, AppResult};
use crate::events::CAPTURE_COMPLETED;

/// Marge (px) entre la capture / les bords du moniteur et l'aperçu.
const MARGIN: i32 = 12;

/// Rectangle en **pixels physiques**.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

/// Calcule le coin haut-gauche de la fenêtre d'aperçu.
///
/// Règle : placement idéal **juste sous** la zone capturée ; si cela dépasse le
/// bas du moniteur, l'aperçu est remonté **à l'intérieur** (bas de la zone
/// capturée). La position est ensuite **bornée** dans le moniteur, marges
/// comprises.
pub fn placement(
    capture: Rect,
    monitor: Rect,
    window_width: i32,
    window_height: i32,
) -> (i32, i32) {
    let min_x = monitor.x + MARGIN;
    let max_x = monitor.x + monitor.width - window_width - MARGIN;
    let min_y = monitor.y + MARGIN;
    let max_y = monitor.y + monitor.height - window_height - MARGIN;

    // Sous la zone capturée, sinon repli à l'intérieur (bas de la capture).
    let mut y = capture.y + capture.height + MARGIN;
    if y > max_y {
        y = capture.y + capture.height - window_height - MARGIN;
    }

    let x = capture.x;

    // Bornage final. `min().max()` garantit `lo <= hi` (sinon `clamp` panique
    // quand la fenêtre est plus grande que le moniteur).
    (
        x.clamp(min_x.min(max_x), max_x.max(min_x)),
        y.clamp(min_y.min(max_y), max_y.max(min_y)),
    )
}

/// Affiche l'aperçu pour un résultat de capture donné.
///
/// Précondition : la fenêtre `preview` est déclarée dans `tauri.conf.json` et
/// donc créée (cachée) au démarrage → son écouteur `capture-completed` est déjà
/// branché quand cet événement est émis.
pub fn show(app: &AppHandle, result: &CaptureResult, monitor: &MonitorInfo) -> AppResult<()> {
    let window = app
        .get_webview_window("preview")
        .ok_or_else(|| AppError::Message("Fenêtre « preview » introuvable.".into()))?;

    // Taille **physique** effective : les tailles déclarées sont logiques, il
    // faut la taille réelle pour un placement juste en DPI mixte.
    let size = window
        .outer_size()
        .map_err(|e| AppError::Message(format!("outer_size : {e}")))?;

    let rect = Rect {
        x: monitor.x,
        y: monitor.y,
        width: monitor.width,
        height: monitor.height,
    };

    // Capture pleine écran : la zone capturée == le moniteur.
    let (x, y) = placement(rect, rect, size.width as i32, size.height as i32);

    window
        .set_position(PhysicalPosition::new(x, y))
        .map_err(|e| AppError::Message(format!("set_position : {e}")))?;

    // L'aperçu ne doit jamais apparaître dans une future capture d'écran.
    let _ = window.set_content_protected(true);

    // Prévenir le front (l'image est prête) AVANT d'afficher.
    app.emit_to("preview", CAPTURE_COMPLETED, result.clone())
        .map_err(|e| AppError::Message(format!("emit preview : {e}")))?;

    window
        .show()
        .map_err(|e| AppError::Message(format!("show preview : {e}")))?;
    window
        .set_focus()
        .map_err(|e| AppError::Message(format!("set_focus preview : {e}")))?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn monitor_1080p() -> Rect {
        Rect { x: 0, y: 0, width: 1920, height: 1080 }
    }

    #[test]
    fn places_below_a_small_capture() {
        let cap = Rect { x: 100, y: 100, width: 400, height: 300 };
        assert_eq!(placement(cap, monitor_1080p(), 380, 320), (100, 412));
    }

    #[test]
    fn falls_back_inside_for_a_full_screen_capture() {
        let cap = Rect { x: 0, y: 0, width: 1920, height: 1080 };
        let (x, y) = placement(cap, monitor_1080p(), 380, 320);
        assert_eq!(x, 12);
        assert_eq!(y, 1080 - 320 - 12);
    }

    #[test]
    fn clamps_to_the_left_and_right_edges() {
        let left = Rect { x: 0, y: 100, width: 50, height: 50 };
        let right = Rect { x: 1900, y: 100, width: 20, height: 20 };
        assert_eq!(placement(left, monitor_1080p(), 380, 320).0, 12);
        assert_eq!(placement(right, monitor_1080p(), 380, 320).0, 1920 - 380 - 12);
    }

    #[test]
    fn works_on_a_secondary_monitor_offset() {
        let mon2 = Rect { x: 1920, y: 0, width: 1280, height: 720 };
        let cap = Rect { x: 1920, y: 0, width: 1280, height: 720 };
        let (x, y) = placement(cap, mon2, 380, 320);
        assert_eq!(x, 1920 + 12);
        assert_eq!(y, 720 - 320 - 12);
    }
}
```

### Étape 3 : Transformer `capture_screen` en flux d'aperçu

Dans `src-tauri/src/commands.rs` :

1. Étendre l'import d'erreur pour `hide_preview` :

```rust
use crate::error::{AppError, AppResult};
```

2. Ajouter `hide_preview` (et importer `Manager`, déjà fait en D1) :

```rust
/// Cache la fenêtre d'aperçu (bouton Fermer, touche Échap, ou délai écoulé).
#[tauri::command]
pub fn hide_preview(app: tauri::AppHandle) -> AppResult<()> {
    if let Some(window) = app.get_webview_window("preview") {
        window
            .hide()
            .map_err(|e| AppError::Message(format!("hide preview : {e}")))?;
    }
    Ok(())
}
```

2. Remplacer le corps de `capture_screen` et ajouter le flux partagé :

```rust
/// Capture le moniteur actif, **copie** l'image, puis affiche l'aperçu.
/// Partagé par la commande front, le tray et le raccourci global (D4).
pub fn capture_screen_and_show(app: &tauri::AppHandle) -> AppResult<CaptureResult> {
    let (image, monitor) = capture::active_image()?;

    // Copie automatique. Une copie impossible (presse-papier occupé) n'empêche
    // pas l'aperçu : on journalise et on poursuit.
    if let Err(e) = crate::clipboard::copy_image(&image) {
        eprintln!("Copie automatique impossible : {e}");
    }

    let result = write_temp_png(&image)?;
    crate::preview::show(app, &result, &monitor)?;
    Ok(result)
}

/// Commande front : capture le moniteur actif et affiche l'aperçu flottant.
#[tauri::command]
pub fn capture_screen(app: tauri::AppHandle) -> AppResult<CaptureResult> {
    capture_screen_and_show(&app)
}
```

### Étape 4 : Adapter le tray au flux complet

Dans `src-tauri/src/tray.rs`, `handle_menu` : le clic « Capturer l'écran » doit
désormais ouvrir l'aperçu.

```rust
        ID_SCREEN => {
            if let Err(e) = crate::commands::capture_screen_and_show(app) {
                eprintln!("Capture depuis le tray impossible : {e}");
            }
        }
```

> `handle_menu(app: &AppHandle, …)` fournit déjà l'`AppHandle` nécessaire.

### Étape 5 : Brancher module, plugin et commande

Dans `src-tauri/src/lib.rs` :

```rust
mod preview;
```

et, dans `invoke_handler`, ajouter :

```rust
            commands::hide_preview,
```

### Étape 6 : Créer la fenêtre d'aperçu (React)

Créer `src/windows/PreviewWindow.tsx` :

```tsx
import { useCallback, useEffect, useRef, useState } from "react";
import { convertFileSrc } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { hidePreview, type CaptureResult } from "../lib/tauri";

/** Délai d'auto-fermeture (ms) : cf. spec Phase 3.3 §4. */
const AUTO_HIDE_MS = 6000;

/**
 * Carte d'aperçu flottant rendue dans la fenêtre `preview`.
 * Deux modes de fermeture : délai (`AUTO_HIDE_MS`) et touche `Échap` ; le
 * survol **suspend** le délai pour laisser le temps d'agir.
 */
function PreviewWindow() {
  const [capture, setCapture] = useState<CaptureResult | null>(null);
  const timer = useRef<number | null>(null);

  const hide = useCallback(() => {
    void hidePreview();
  }, []);

  const armAutoHide = useCallback(() => {
    if (timer.current !== null) window.clearTimeout(timer.current);
    timer.current = window.setTimeout(hide, AUTO_HIDE_MS);
  }, [hide]);

  const pauseAutoHide = useCallback(() => {
    if (timer.current !== null) window.clearTimeout(timer.current);
    timer.current = null;
  }, []);

  // Écoute de chaque nouvelle capture.
  useEffect(() => {
    const unlisten = listen<CaptureResult>("capture-completed", (event) => {
      setCapture(event.payload);
      armAutoHide();
    });
    return () => {
      void unlisten.then((off) => off());
    };
  }, [armAutoHide]);

  // `Échap` ferme l'aperçu.
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") hide();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [hide]);

  // Nettoyage du minuteur au démontage.
  useEffect(() => () => pauseAutoHide(), [pauseAutoHide]);

  if (!capture) return null;

  return (
    <div
      className="glass-card m-2 overflow-hidden"
      onMouseEnter={pauseAutoHide}
      onMouseLeave={armAutoHide}
    >
      <header className="flex items-center justify-between gap-2 px-3 py-2 text-[12px]">
        <span className="text-muted">
          <b className="text-ink">Capture</b> · {capture.width} × {capture.height}{" "}
          <span className="ml-1 rounded-full bg-success/15 px-2 py-0.5 text-[11px] text-success">
            Copié ✓
          </span>
        </span>
        <button
          type="button"
          onClick={hide}
          title="Fermer (Échap)"
          className="rounded-md px-1.5 text-muted transition hover:bg-white/10 hover:text-ink"
        >
          ✕
        </button>
      </header>

      <div className="px-3">
        <img
          src={convertFileSrc(capture.path)}
          alt="Aperçu de la capture"
          className="max-h-[180px] w-full rounded-[10px] border border-line object-contain"
        />
      </div>

      <footer className="flex gap-2 p-3">
        <button
          type="button"
          onClick={hide}
          className="rounded-[10px] border border-white/15 bg-white/5 px-3 py-1.5 text-[12px] font-semibold text-ink transition hover:bg-white/10 active:scale-[0.98]"
        >
          Fermer
        </button>
      </footer>
    </div>
  );
}

export default PreviewWindow;
```

### Étape 7 : Router les fenêtres dans `main.tsx`

Remplacer le contenu de `src/main.tsx` par :

```tsx
import React from "react";
import ReactDOM from "react-dom/client";
import { getCurrentWindow } from "@tauri-apps/api/window";
import App from "./App";
import PreviewWindow from "./windows/PreviewWindow";
import "./index.css";

// `label` est fourni au démarrage par Tauri (aucun IPC).
const label = getCurrentWindow().label;

// La fenêtre d'aperçu doit laisser voir le bureau à travers (coin arrondi).
if (label === "preview") {
  document.documentElement.classList.add("window-preview");
}

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    {label === "preview" ? <PreviewWindow /> : <App />}
  </React.StrictMode>,
);
```

### Étape 8 : Rendre le fond transparent pour l'aperçu

Dans `src/index.css`, à la fin du fichier :

```css
/* Fenêtre d'aperçu : fond transparent (l'ombre est portée par la carte). */
.window-preview,
.window-preview body {
  background: transparent;
}
```

### Étape 9 : Ajouter le wrapper `hidePreview`

Dans `src/lib/tauri.ts` :

```ts
/** Masque la fenêtre d'aperçu (Rust détient la fenêtre). */
export function hidePreview(): Promise<void> {
  return invoke<void>("hide_preview");
}
```

### Étape 10 : Vérifier la compilation et les tests (PowerShell)

```powershell
cd C:\dev\10_ScreenCapt\SceenCapt_app
npx tsc --noEmit
cd src-tauri
cargo test
```

Attendu : `tsc` silencieux ; `cargo test` → **7 tests** au vert
(3 `settings` + 4 `preview`).

### Étape 11 : Vérifier le flux (PowerShell)

```powershell
cd C:\dev\10_ScreenCapt\SceenCapt_app
npm run tauri dev
```

1. Cliquer *Capturer l'écran* (ou tray → *Capturer l'écran*) : une **carte
   d'aperçu** apparaît, avec l'image, les dimensions et le badge **Copié ✓**.
2. **Ctrl+V** dans Paint : l'image s'insère (copie automatique).
3. `Échap` ferme l'aperçu ; un **second** déclenchement le rouvre.
4. Laisser sans agir **~6 s** → fermeture automatique. Survoler la carte →
   le compte à rebours est **suspendu**.
5. Déplacer le curseur sur un second écran et déclencher : l'aperçu apparaît
   **sur ce moniteur**.

### Étape 12 : Commit

```bash
git add src-tauri/tauri.conf.json src-tauri/capabilities/default.json \
        src-tauri/src/preview.rs src-tauri/src/commands.rs src-tauri/src/tray.rs \
        src-tauri/src/lib.rs src/windows/PreviewWindow.tsx src/main.tsx \
        src/index.css src/lib/tauri.ts
git -c user.name="DjoAHP" -c user.email="djo@local" \
  commit -m "feat(sp1-D2): fenetre d'apercu flottant (flux capture -> copie -> apercu)"
```

---

## Task D3 — Actions de l'aperçu (Enregistrer · Annoter · Épingler · Fermer)

**Files :**
- Modify: `src-tauri/src/commands.rs`
- Modify: `src-tauri/src/lib.rs`
- Modify: `src/lib/tauri.ts`
- Modify: `src/windows/PreviewWindow.tsx`

### Étape 1 : Ajouter la commande `save_capture`

Dans `src-tauri/src/commands.rs`, en fin de fichier :

```rust
/// Enregistre la capture `path` dans le dossier configuré et renvoie le chemin
/// final. Le format reste **PNG** pour ce jalon : la conversion JPEG/WebP et le
/// nommage modèle relèvent du jalon E1.
#[tauri::command]
pub fn save_capture(app: tauri::AppHandle, path: String) -> AppResult<String> {
    let settings = crate::settings::load(&app)?;

    let dir = std::path::PathBuf::from(&settings.save_dir);
    std::fs::create_dir_all(&dir)?;

    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let dest = dir.join(format!("ScreenCapt-{stamp}.png"));

    std::fs::copy(&path, &dest)?;
    Ok(dest.to_string_lossy().into_owned())
}
```

### Étape 2 : Enregistrer la commande

Dans `src-tauri/src/lib.rs`, `invoke_handler` :

```rust
            commands::save_capture,
```

### Étape 3 : Exposer `saveCapture` au front

Dans `src/lib/tauri.ts` :

```ts
/** Enregistre la capture dans le dossier configuré ; renvoie le chemin final. */
export function saveCapture(path: string): Promise<string> {
  return invoke<string>("save_capture", { path });
}
```

### Étape 4 : Compléter les actions dans l'aperçu

Dans `src/windows/PreviewWindow.tsx` :

1. Mettre à jour l'import :

```tsx
import { hidePreview, saveCapture, type CaptureResult } from "../lib/tauri";
```

2. Ajouter l'état du toast d'enregistrement, sous `const [capture, setCapture]` :

```tsx
  const [saved, setSaved] = useState("");
```

3. Réinitialiser le toast à chaque nouvelle capture (dans le `listen`) :

```tsx
      setCapture(event.payload);
      setSaved("");
      armAutoHide();
```

4. Ajouter l'action d'enregistrement, avant `if (!capture) return null;` :

```tsx
  const onSave = useCallback(async () => {
    if (!capture) return;
    try {
      const dest = await saveCapture(capture.path);
      const name = dest.split(/[\\/]/).pop() ?? dest;
      setSaved(`Enregistré ✓ ${name}`);
      armAutoHide();
    } catch (e) {
      setSaved(`Échec : ${e}`);
    }
  }, [capture, armAutoHide]);
```

5. Remplacer le `<footer>` par les **quatre actions** (cf. maquette
   `capture-flow.html`, §2) :

```tsx
      <footer className="flex flex-wrap items-center gap-2 p-3">
        <button
          type="button"
          onClick={onSave}
          className="rounded-[10px] bg-accent px-3 py-1.5 text-[12px] font-semibold text-canvas transition hover:brightness-110 active:scale-[0.98]"
        >
          Enregistrer
        </button>
        <button
          type="button"
          disabled
          title="Bientôt — éditeur d'annotation (SP2)"
          className="cursor-not-allowed rounded-[10px] border border-white/15 bg-white/5 px-3 py-1.5 text-[12px] font-semibold text-muted opacity-50"
        >
          Annoter
        </button>
        <button
          type="button"
          disabled
          title="Bientôt — épinglage à l'écran (SP4)"
          className="cursor-not-allowed rounded-[10px] border border-white/15 bg-white/5 px-3 py-1.5 text-[12px] font-semibold text-muted opacity-50"
        >
          Épingler
        </button>
        <button
          type="button"
          onClick={hide}
          className="rounded-[10px] border border-white/15 bg-white/5 px-3 py-1.5 text-[12px] font-semibold text-ink transition hover:bg-white/10 active:scale-[0.98]"
        >
          Fermer
        </button>
        {saved && (
          <span className="ml-auto text-[11px] text-success">{saved}</span>
        )}
      </footer>
```

### Étape 5 : Vérifier (PowerShell)

```powershell
cd C:\dev\10_ScreenCapt\SceenCapt_app
npx tsc --noEmit
cd src-tauri
cargo build
```

Attendu : aucune erreur.

```powershell
cd C:\dev\10_ScreenCapt\SceenCapt_app
npm run tauri dev
```

1. Capturer → **Enregistrer** → un toast `Enregistré ✓ ScreenCapt-<ts>.png`
   apparaît ; le fichier existe dans `…\Pictures\ScreenCapt\` (ou le dossier de
   `settings.save_dir`).
2. Les boutons **Annoter** et **Épingler** sont bien **désactivés** (infobulle).
3. **Fermer** caché la fenêtre.

### Étape 6 : Commit

```bash
git add src-tauri/src/commands.rs src-tauri/src/lib.rs src/lib/tauri.ts \
        src/windows/PreviewWindow.tsx
git -c user.name="DjoAHP" -c user.email="djo@local" \
  commit -m "feat(sp1-D3): actions de l'apercu (enregistrer + placeholders annoter/epingler)"
```

---

## Task D4 — Raccourci global + exclusion des captures

**Files :**
- Modify: `src-tauri/Cargo.toml`
- Create: `src-tauri/src/hotkeys.rs`
- Modify: `src-tauri/src/settings.rs`
- Modify: `src-tauri/src/lib.rs`

### Étape 1 : Ajouter la dépendance

Dans `src-tauri/Cargo.toml`, `[dependencies]`, après `tauri-plugin-store` :

```toml
# Raccourcis clavier globaux (jalon D) — enregistrés côté Rust, aucune
# capability JS requise.
tauri-plugin-global-shortcut = "2"
```

### Étape 2 : Ajouter `load_or_default` aux réglages

Dans `src-tauri/src/settings.rs`, dans `impl Settings`, après `defaults` :

```rust
    /// Charge les réglages persistés, ou retombe sur les valeurs par défaut si
    /// le fichier est illisible (on ne bloque jamais le démarrage).
    pub fn load_or_default(app: &tauri::AppHandle) -> Self {
        load(app).unwrap_or_else(|_| Settings::defaults(app))
    }
```

### Étape 3 : Écrire le module `hotkeys.rs`

Créer `src-tauri/src/hotkeys.rs` :

```rust
//! Raccourcis clavier globaux (jalon D).
//!
//! Un seul raccourci est actif : la capture d'écran (`settings.hotkeys.screen`,
//! par défaut `Ctrl+Shift+1`). Les raccourcis fenêtre et zone seront branchés
//! aux jalons F et G.
//!
//! L'enregistrement se fait **côté Rust** : aucune capability JS n'est requise,
//! et le raccourci est actif même quand ScreenCapt est en arrière-plan.

use tauri::App;
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};

use crate::settings::Settings;

/// Enregistre les raccourcis globaux à partir des réglages persistés.
pub fn init(app: &App) -> tauri::Result<()> {
    let accelerator = Settings::load_or_default(app.handle()).hotkeys.screen;

    let result = app.global_shortcut().on_shortcut(
        accelerator.as_str(),
        move |app, _shortcut, event| {
            // Déclenchement à l'**appui** uniquement (évite le doublon relâchement).
            if event.state == ShortcutState::Pressed {
                if let Err(e) = crate::commands::capture_screen_and_show(app) {
                    eprintln!("Capture via raccourci impossible : {e}");
                }
            }
        },
    );

    // Un raccourci déjà pris par une autre application ne doit pas empêcher le
    // démarrage : on journalise et on continue.
    if let Err(e) = result {
        eprintln!("Raccourci « {accelerator} » non enregistré : {e}");
    }

    Ok(())
}
```

### Étape 4 : Brancher plugin, module, hotkeys et exclusion

Dans `src-tauri/src/lib.rs` :

1. Ajouter le module :

```rust
mod hotkeys;
```

2. Enregistrer le plugin, **après** `tauri_plugin_store` :

```rust
        .plugin(tauri_plugin_store::Builder::default().build())
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .plugin(tauri_plugin_opener::init())
```

3. Dans le bloc `if let Some(window) = app.get_webview_window("main") { … }` du
   `setup`, après `window.set_icon(icon)?;`, ajouter :

```rust
                // La fenêtre principale ne doit jamais apparaître dans une
                // capture d'écran de l'application (WDA_EXCLUDEFROMCAPTURE).
                let _ = window.set_content_protected(true);
```

4. Dans le `setup`, après `crate::tray::init(app)?;`, enregistrer les raccourcis :

```rust
            // Raccourcis globaux (jalon D4).
            crate::hotkeys::init(app)?;
```

### Étape 5 : Vérifier compilation et tests (PowerShell)

```powershell
cd C:\dev\10_ScreenCapt\SceenCapt_app
npx tsc --noEmit
cd src-tauri
cargo test
```

Attendu : `tsc` silencieux ; `cargo test` → **7 tests** au vert.
En cas de conflit de version de `tauri-plugin-global-shortcut`, vérifier que la
version résolue est **2.4.x** (`cargo tree -p tauri-plugin-global-shortcut`).

### Étape 6 : Vérifier le raccourci et l'exclusion (PowerShell)

```powershell
cd C:\dev\10_ScreenCapt\SceenCapt_app
npm run tauri dev
```

1. Depuis **n'importe quelle** fenêtre, appuyer sur **Ctrl+Shift+1** : capture
   du moniteur actif + copie + aperçu.
2. **Ctrl+V** dans Paint : l'image collée.
3. Ouvrir la fenêtre d'aperçu, puis appuyer de nouveau **Ctrl+Shift+1** (l'écran
   est capturé **avec** l'aperçu visible) : la **carte d'aperçu ne doit PAS**
   figurer dans la nouvelle image, ni la fenêtre principale.
4. (Robustesse) Si un autre logiciel détient déjà `Ctrl+Shift+1`, l'app démarre
   quand même et journalise l'échec.

### Étape 7 : Commit

```bash
git add src-tauri/Cargo.toml src-tauri/Cargo.lock src-tauri/src/hotkeys.rs \
        src-tauri/src/settings.rs src-tauri/src/lib.rs
git -c user.name="DjoAHP" -c user.email="djo@local" \
  commit -m "feat(sp1-D4): raccourci global (Ctrl+Shift+1) + exclusion des captures"
```

---

## Critères d'acceptation du jalon D

- **Ctrl+Shift+1** (configurable plus tard) capture le **moniteur actif**,
  **copie** dans le presse-papier et affiche l'**aperçu flottant**.
- L'aperçu apparaît **sous / à proximité** de la capture, puis se **repositionne**
  pour rester dans l'écran ; il gère le **multi-écrans** (décalage d'origine).
- L'aperçu propose : **Enregistrer** (fonctionnel) · **Annoter** (désactivé) ·
  **Épingler** (désactivé) · **Fermer**.
- Fermeture par **délai (~6 s)**, **Échap** ou **Fermer** ; survol = pause.
- **Enregistrer** écrit le PNG dans `settings.save_dir`.
- Les fenêtres de l'app (**main**, **preview**) **n'apparaissent pas** dans les
  captures (`WDA_EXCLUDEFROMCAPTURE`).
- `npx tsc --noEmit` propre · `cargo test` : **7 tests** au vert
  (3 `settings` + 4 `preview`).

## Risques et parades

| Risque | Parade |
|---|---|
| `set_content_protected` absent de la version verrouillée | Méthode confirmée en **tauri 2.13.0** ; sinon, repli `SetWindowDisplayAffinity(hwnd, WDA_EXCLUDEFROMCAPTURE)` via le crate `windows` (feature `Win32_UI_WindowsAndMessaging` déjà active) |
| Événement `capture-completed` émis avant que l'aperçu n'écoute | La fenêtre `preview` est **créée cachée au démarrage** (déclarée dans `tauri.conf.json`), donc son `listen` est branché avant toute capture |
| Fenêtre transparente « noire » sur Windows | `transparent:true` + `shadow:false` + fond CSS transparent (`window-preview`) ; si besoin, désactiver `couleurs`/accélération de transparence Windows |
| Raccourci déjà utilisé par un autre logiciel | Échec **journalisé**, pas fatal ; le raccourci reste configurable (jalon E) |
| `cargo test` bloqué par `../dist` manquant | lancer `npm run build` **une fois** |
| Binaires natifs (Tauri/Rust) | Toujours builder sous **Windows (PowerShell)** : **ne jamais** lancer `tauri`/`cargo` depuis WSL |

## Suite (hors de ce plan)

Après validation du jalon D : **E** (enregistrement soigné + préférences UI),
puis **F** (capture de fenêtre), **G** (capture de zone sur overlay gelé),
**H** (bibliothèque SQLite). La **barre flottante des modes** (`floating-bar.html`,
disposition A) constituera un **jalon dédié** ultérieur.
