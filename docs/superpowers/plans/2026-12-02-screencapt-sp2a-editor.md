# SP2a — Éditeur d'annotation (v1) · Plan d'implémentation

> **For agentic workers:** REQUIRED SUB-SKILL: Use `subagent-driven-development` (recommended) or `executing-plans` to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Livrer l'éditeur d'annotation SP2a (fenêtre dédiée, outils Flèche/Rectangle/Ellipse/Texte, couleur & épaisseur, Annuler/Rétablir, Copier & Enregistrer).

**Architecture:** Nouvelle fenêtre Tauri `editor` préchargée cachée (comme `overlay`/`preview`). Un `<canvas>` unique affiche l'image native et un **modèle vectoriel** de formes (`shapes[]`). Le front produit un PNG aplati et l'envoie au backend en **binaire** (`Uint8Array` → `tauri::ipc::Request`/`InvokeBody::Raw`) ; Rust réutilise `clipboard::copy_image` (CF_DIB) et `storage::encode`.

**Tech Stack:** Tauri 2, Rust (`image`, `windows`), React 19, TypeScript, Tailwind CSS v4. Cible Windows.

**Spec de référence :** `docs/superpowers/specs/2026-12-02-screencapt-sp2a-editor-design.md`.

> **Note (2026-12-02) — plan exécuté (Tasks 1-8 réalisées).** Écarts par rapport
> à ce plan (cf. note en tête de la spec) : **l'outil Texte a été retiré**,
> correctif `img.crossOrigin = "anonymous"` pour rendre le canvas exportable, et
> la fenêtre `editor` ajoutée aux capabilities puis **cachée** à la fermeture.
> Les passages de ce plan concernant l'outil Texte sont donc **historiques**.

---

## Note sur les tests

- **Backend Rust** : TDD strict (`cargo test`), comme dans le reste du dépôt. Les helpers d'export sont **purs** et donc testables sans WebView.
- **Front** : le projet n'a **aucun runner de test** (pas de Vitest) — décision assumée (YAGNI, cf. `AGENTS.md`). La vérification front se fait par `npx tsc --noEmit` + **contrôle manuel**. Ne pas introduire Vitest dans ce plan.
- **Environnement** : `cargo test` et `tauri dev` s'exécutent **sous Windows (PowerShell)** ; WSL ne compile pas le natif. `npx tsc --noEmit` fonctionne dans les deux.
- **Commits** : `git -c user.name="DjoAHP" -c user.email="djo@local" commit -m "..."`.
- Branche de travail : `feat/sp2a-editor`.

---

## Structure des fichiers

| Fichier | Nature | Responsabilité |
|---|---|---|
| `src-tauri/src/editor.rs` | **créé** | ouvrir/fermer la fenêtre `editor` + helpers purs d'export (`rgba_to_capture_image`, `decode_png…`) + tests |
| `src-tauri/src/events.rs` | modifié | constante `EDITOR_OPENED` |
| `src-tauri/tauri.conf.json` | modifié | fenêtre `editor` |
| `src-tauri/src/commands.rs` | modifié | `open_editor`, `hide_editor`, `copy_edited_image`, `save_edited_image` |
| `src-tauri/src/lib.rs` | modifié | `mod editor;` + enregistrement des commandes |
| `src/lib/tauri.ts` | modifié | `openEditor`, `hideEditor`, `copyEditedImage`, `saveEditedImage` |
| `src/lib/editor/shapes.ts` | **créé** | types `Shape` + géométrie pure (normalisation, construction, dégénérescence) |
| `src/lib/editor/draw.ts` | **créé** | rendu canvas (`render`, `drawShape`) |
| `src/windows/EditorWindow.tsx` | **créé** | UI éditeur (état, interactions, export) |
| `src/main.tsx` | modifié | routage `label === "editor"` |
| `src/windows/PreviewWindow.tsx` | modifié | câbler le bouton « Annoter » |

---

## Task 1 : Backend — helpers purs d'export (`editor.rs`)

**Files:**
- Create: `src-tauri/src/editor.rs`

- [ ] **Step 1 : Écrire les tests qui échouent**

Créer `src-tauri/src/editor.rs` avec **uniquement** le squelette et les tests (les fonctions n'existent pas encore → la compilation échoue, c'est le rouge attendu) :

```rust
//! Fenêtre d'édition des annotations (SP2a).
//!
//! Deux responsabilités, comme `preview.rs` :
//! - **ouvrir/fermer** la fenêtre `editor` (effets système, ajoutés à la Task 2) ;
//! - convertir le **PNG aplati** produit par le canvas en `CaptureImage` /
//!   `DynamicImage` (helpers purs, testables sans WebView).

use image::DynamicImage;

use crate::capture::CaptureImage;
use crate::error::{AppError, AppResult};

#[cfg(test)]
mod tests {
    use super::*;
    use image::{codecs::png::PngEncoder, ExtendedColorType, ImageEncoder};

    /// Encode un PNG 1×1 (couleur donnée) en mémoire.
    fn png_1x1(r: u8, g: u8, b: u8, a: u8) -> Vec<u8> {
        let src = image::RgbaImage::from_pixel(1, 1, image::Rgba([r, g, b, a]));
        let mut out = Vec::new();
        PngEncoder::new(&mut out)
            .write_image(src.as_raw(), 1, 1, ExtendedColorType::Rgba8)
            .unwrap();
        out
    }

    #[test]
    fn rgba_is_swapped_to_bgra_and_alpha_is_forced_opaque() {
        // 2 pixels : rouge pur, bleu pur. L'alpha d'entrée est ignoré.
        let rgba = [255, 0, 0, 10, 0, 0, 255, 20];
        let img = rgba_to_capture_image(2, 1, &rgba);
        assert_eq!((img.width, img.height), (2, 1));
        assert_eq!(img.pixels, vec![0, 0, 255, 255, 255, 0, 0, 255]);
    }

    #[test]
    fn decode_png_to_capture_keeps_size_and_swaps_channels() {
        let img = decode_png_to_capture(&png_1x1(255, 0, 0, 255)).unwrap();
        assert_eq!((img.width, img.height), (1, 1));
        assert_eq!(img.pixels, vec![0, 0, 255, 255]); // BGRA
    }

    #[test]
    fn invalid_bytes_are_reported_as_an_error() {
        assert!(decode_png_to_capture(&[0, 1, 2, 3]).is_err());
    }
}
```

- [ ] **Step 2 : Vérifier que ça échoue (Windows)**

Run (PowerShell) : `cargo test --manifest-path src-tauri/Cargo.toml editor::`
Expected : **échec de compilation** — `cannot find function rgba_to_capture_image` / `decode_png_to_capture`.

- [ ] **Step 3 : Implémenter les helpers**

Insérer le code ci-dessous **avant** le module `tests` :

```rust
/// Convertit des pixels **RGBA** en `CaptureImage` (pixels **BGRA**), format
/// attendu par le presse-papier (`clipboard::copy_image` écrit les octets tels
/// quels dans un DIB 32 bits). L'alpha est forcé opaque : le DIB l'ignore.
pub fn rgba_to_capture_image(width: i32, height: i32, rgba: &[u8]) -> CaptureImage {
    let mut pixels = Vec::with_capacity(rgba.len());
    for px in rgba.chunks_exact(4) {
        pixels.push(px[2]); // Bleu (le RGBA source est Rouge, Vert, Bleu)
        pixels.push(px[1]); // Vert
        pixels.push(px[0]); // Rouge
        pixels.push(255); // Alpha opaque
    }
    CaptureImage { width, height, pixels }
}

/// Décode un PNG en mémoire → `CaptureImage` prêt pour le presse-papier.
pub fn decode_png_to_capture(png: &[u8]) -> AppResult<CaptureImage> {
    let image = decode_png(png)?;
    let rgba = image.to_rgba8();
    Ok(rgba_to_capture_image(
        rgba.width() as i32,
        rgba.height() as i32,
        rgba.as_raw(),
    ))
}

/// Décode un PNG en mémoire → `DynamicImage` (pour l'enregistrement).
pub fn decode_png(png: &[u8]) -> AppResult<DynamicImage> {
    image::load_from_memory(png).map_err(|e| AppError::Message(format!("PNG illisible : {e}")))
}
```

- [ ] **Step 4 : Vérifier que ça passe (Windows)**

Run : `cargo test --manifest-path src-tauri/Cargo.toml editor::`
Expected : **3 tests OK**.

- [ ] **Step 5 : Commit**

```bash
git add src-tauri/src/editor.rs
git commit -m "feat(sp2a): helpers d'export PNG → CaptureImage/DynamicImage"
```

---

## Task 2 : Backend — événement + fenêtre `editor`

**Files:**
- Modify: `src-tauri/src/events.rs` (ajout en fin de fichier)
- Modify: `src-tauri/tauri.conf.json` (`app.windows`)
- Modify: `src-tauri/src/lib.rs` (déclaration du module)
- Modify: `src-tauri/src/editor.rs` (fonctions `open`/`hide`)

- [ ] **Step 1 : Déclarer l'événement**

Ajouter à la fin de `src-tauri/src/events.rs` :

```rust
/// L'éditeur vient d'être ouvert : le front doit (re)charger l'image `path`.
pub const EDITOR_OPENED: &str = "editor-opened";
```

- [ ] **Step 2 : Déclarer la fenêtre**

Dans `src-tauri/tauri.conf.json`, après l'objet de la fenêtre `"floating-bar"`, ajouter (attention à la virgule séparatrice) :

```jsonc
      {
        "label": "editor",
        "title": "Éditeur",
        "width": 1000,
        "height": 700,
        "minWidth": 720,
        "minHeight": 520,
        "resizable": true,
        "decorations": true,
        "theme": "Dark",
        "visible": false,
        "focus": false,
        "center": true
      }
```

- [ ] **Step 3 : Déclarer le module**

Dans `src-tauri/src/lib.rs`, ajouter la ligne suivante **après** `mod commands;` (ordre alphabétique) :

```rust
mod editor;
```

- [ ] **Step 4 : Implémenter `open`/`hide`**

Dans `src-tauri/src/editor.rs`, ajouter les imports en tête (compléter l'existant) :

```rust
use tauri::{AppHandle, Emitter, Manager};

use crate::events::EDITOR_OPENED;
```

Puis ajouter, **avant** le module `tests` :

```rust
/// Label de la fenêtre Tauri (doit correspondre à `tauri.conf.json`).
pub const LABEL: &str = "editor";

/// Ouvre l'éditeur sur l'image `path`.
///
/// Précondition : la fenêtre `editor` est déclarée dans `tauri.conf.json` et
/// donc créée (cachée) au démarrage → son écouteur `editor-opened` est déjà
/// branché quand l'événement est émis.
pub fn open(app: &AppHandle, path: &str) -> AppResult<()> {
    // L'aperçu laisse la place à l'éditeur.
    if let Some(preview) = app.get_webview_window("preview") {
        let _ = preview.hide();
    }

    let window = app
        .get_webview_window(LABEL)
        .ok_or_else(|| AppError::Message(format!("Fenêtre « {LABEL} » introuvable.")))?;

    // Prévenir le front (l'image est prête) AVANT d'afficher.
    app.emit_to(LABEL, EDITOR_OPENED, path.to_string())
        .map_err(|e| AppError::Message(format!("emit {LABEL} : {e}")))?;

    window
        .show()
        .map_err(|e| AppError::Message(format!("show {LABEL} : {e}")))?;
    window
        .set_focus()
        .map_err(|e| AppError::Message(format!("set_focus {LABEL} : {e}")))?;
    Ok(())
}

/// Masque l'éditeur.
pub fn hide(app: &AppHandle) -> AppResult<()> {
    if let Some(window) = app.get_webview_window(LABEL) {
        window
            .hide()
            .map_err(|e| AppError::Message(format!("hide {LABEL} : {e}")))?;
    }
    Ok(())
}
```

> `lib.rs` aura un avertissement `editor` non utilisé tant que les commandes (Task 3) ne l'appellent pas. C'est attendu ; on le traite en Task 3.

- [ ] **Step 5 : Vérifier la config (Windows)**

Run : `cargo check --manifest-path src-tauri/Cargo.toml`
Expected : compile (build script `tauri-build` valide le JSON de `tauri.conf.json`).

- [ ] **Step 6 : Commit**

```bash
git add src-tauri/src/events.rs src-tauri/tauri.conf.json src-tauri/src/lib.rs src-tauri/src/editor.rs
git commit -m "feat(sp2a): fenêtre editor + événement editor-opened"
```

---

## Task 3 : Backend — commandes Tauri

**Files:**
- Modify: `src-tauri/src/commands.rs` (ajout en fin de fichier)
- Modify: `src-tauri/src/lib.rs` (`generate_handler!`)

- [ ] **Step 1 : Ajouter les commandes**

Ajouter à la fin de `src-tauri/src/commands.rs` :

```rust
/// Ouvre l'éditeur d'annotation sur l'image `path` (SP2a).
#[tauri::command]
pub fn open_editor(app: tauri::AppHandle, path: String) -> AppResult<()> {
    crate::editor::open(&app, &path)
}

/// Masque l'éditeur d'annotation.
#[tauri::command]
pub fn hide_editor(app: tauri::AppHandle) -> AppResult<()> {
    crate::editor::hide(&app)
}

/// Copie l'image annotée (PNG aplati, **corps binaire**) dans le presse-papier.
///
/// Le front appelle `invoke("copy_edited_image", pngBytes)` : le corps de la
/// requête est brut (`InvokeBody::Raw`), pas un objet JSON.
#[tauri::command]
pub fn copy_edited_image(request: tauri::ipc::Request) -> AppResult<()> {
    let tauri::ipc::InvokeBody::Raw(png) = request.body() else {
        return Err(AppError::Message("Corps de requête binaire attendu.".into()));
    };
    let image = crate::editor::decode_png_to_capture(png)?;
    crate::clipboard::copy_image(&image)
}

/// Enregistre l'image annotée (PNG aplati, **corps binaire**) au format des
/// réglages ; renvoie le chemin final.
#[tauri::command]
pub fn save_edited_image(app: tauri::AppHandle, request: tauri::ipc::Request) -> AppResult<String> {
    let tauri::ipc::InvokeBody::Raw(png) = request.body() else {
        return Err(AppError::Message("Corps de requête binaire attendu.".into()));
    };
    let image = crate::editor::decode_png(png)?;

    let settings = crate::settings::load(&app)?;
    let dir = std::path::PathBuf::from(&settings.save_dir);
    std::fs::create_dir_all(&dir)?;

    let name = crate::storage::naming::file_name(
        &crate::storage::naming::timestamp(),
        crate::storage::extension(settings.format),
    );
    let dest = dir.join(name);
    crate::storage::encode(&image, &dest, settings.format)?;
    Ok(dest.to_string_lossy().into_owned())
}
```

- [ ] **Step 2 : Enregistrer les commandes**

Dans `src-tauri/src/lib.rs`, dans l'appel `tauri::generate_handler![...]`, ajouter après `commands::set_settings,` :

```rust
            commands::open_editor,
            commands::hide_editor,
            commands::copy_edited_image,
            commands::save_edited_image,
```

- [ ] **Step 3 : Vérifier (Windows)**

Run : `cargo test --manifest-path src-tauri/Cargo.toml`
Expected : compile **sans avertissement** `module éditeur inutilisé` + tous les tests OK.

> Si le build se plaint que `AppHandle` ne peut pas cohabiter avec `Request`, appliquer le repli documenté (spec §6.4) : passer `Vec<u8>` en argument JSON. À n'utiliser que si nécessaire.

- [ ] **Step 4 : Commit**

```bash
git add src-tauri/src/commands.rs src-tauri/src/lib.rs
git commit -m "feat(sp2a): commandes open/hide/export de l'éditeur"
```

---

## Task 4 : Front — pont typé (`tauri.ts`)

**Files:**
- Modify: `src/lib/tauri.ts` (ajout en fin de fichier)

- [ ] **Step 1 : Ajouter les fonctions**

Ajouter à la fin de `src/lib/tauri.ts` :

```ts
/** Ouvre l'éditeur d'annotation sur l'image `path`. */
export function openEditor(path: string): Promise<void> {
  return invoke<void>("open_editor", { path });
}

/** Masque l'éditeur d'annotation. */
export function hideEditor(): Promise<void> {
  return invoke<void>("hide_editor");
}

/** Copie l'image annotée (PNG aplati) dans le presse-papier. */
export function copyEditedImage(png: Uint8Array): Promise<void> {
  return invoke<void>("copy_edited_image", png);
}

/** Enregistre l'image annotée (PNG aplati) ; renvoie le chemin final. */
export function saveEditedImage(png: Uint8Array): Promise<string> {
  return invoke<string>("save_edited_image", png);
}
```

> `invoke(cmd, args)` accepte un `Uint8Array` comme corps brut (contrat Tauri 2). `png` est donc envoyé en binaire, non en JSON.

- [ ] **Step 2 : Vérifier**

Run : `npx tsc --noEmit`
Expected : 0 erreur.

- [ ] **Step 3 : Commit**

```bash
git add src/lib/tauri.ts
git commit -m "feat(sp2a): pont TS de l'éditeur (open/hide/copy/save)"
```

---

## Task 5 : Front — modèle & rendu (`shapes.ts`, `draw.ts`)

**Files:**
- Create: `src/lib/editor/shapes.ts`
- Create: `src/lib/editor/draw.ts`

- [ ] **Step 1 : Créer `shapes.ts`**

```ts
// Modèle vectoriel des annotations (SP2a) + géométrie pure.
// Les formes sont stockées en coordonnées NATIVES de l'image ; l'affichage seul
// est mis à l'échelle.

/** Outils disponibles en SP2a (SP2b ajoutera Stylo/Recadrage). */
export type ToolId = "arrow" | "rect" | "ellipse" | "text";

interface Base {
  color: string;
  /** Épaisseur du trait (2 | 4 | 6). */
  width: number;
}

export interface ArrowShape extends Base {
  type: "arrow";
  x1: number;
  y1: number;
  x2: number;
  y2: number;
}
export interface RectShape extends Base {
  type: "rect";
  x: number;
  y: number;
  w: number;
  h: number;
}
export interface EllipseShape extends Base {
  type: "ellipse";
  x: number;
  y: number;
  w: number;
  h: number;
}
export interface TextShape extends Base {
  type: "text";
  x: number;
  y: number;
  text: string;
  size: number;
}

export type Shape = ArrowShape | RectShape | EllipseShape | TextShape;

export interface Point {
  x: number;
  y: number;
}

/** Palette de l'éditeur (cyan = accent par défaut). */
export const COLORS = ["#22C3E6", "#F87171", "#FBBF24", "#E7EAF3", "#34D399"] as const;

/** Épaisseurs proposées. */
export const WIDTHS = [2, 4, 6] as const;

/** Taille du texte dérivée de l'épaisseur (évite un réglage séparé en SP2a). */
export function textSize(width: number): number {
  return 14 + (width - 2) * 4;
}

/** Boîte normalisée à partir de deux coins (gère un glisser « à l'envers »). */
export function normalizeRect(a: Point, b: Point): { x: number; y: number; w: number; h: number } {
  return {
    x: Math.min(a.x, b.x),
    y: Math.min(a.y, b.y),
    w: Math.abs(b.x - a.x),
    h: Math.abs(b.y - a.y),
  };
}

/** Construit la forme correspondant à l'outil, du point `a` au point `b`. */
export function makeShape(tool: ToolId, color: string, width: number, a: Point, b: Point): Shape {
  if (tool === "arrow") {
    return { type: "arrow", color, width, x1: a.x, y1: a.y, x2: b.x, y2: b.y };
  }
  const r = normalizeRect(a, b);
  return tool === "rect"
    ? { type: "rect", color, width, ...r }
    : { type: "ellipse", color, width, ...r };
}

/** Vrai pour une forme trop petite pour être intentionnelle (clic parasite). */
export function isDegenerate(s: Shape): boolean {
  switch (s.type) {
    case "arrow":
      return Math.hypot(s.x2 - s.x1, s.y2 - s.y1) < 4;
    case "rect":
    case "ellipse":
      return s.w < 3 || s.h < 3;
    case "text":
      return s.text.trim().length === 0;
  }
}
```

- [ ] **Step 2 : Créer `draw.ts`**

```ts
// Rendu des annotations sur un canvas 2D.
import type { Shape } from "./shapes";

/** Pointe de flèche pleine, proportionnelle à l'épaisseur du trait. */
function drawArrowHead(ctx: CanvasRenderingContext2D, s: Extract<Shape, { type: "arrow" }>): void {
  const angle = Math.atan2(s.y2 - s.y1, s.x2 - s.x1);
  const size = 8 + s.width * 2.5;
  ctx.beginPath();
  ctx.moveTo(s.x2, s.y2);
  ctx.lineTo(
    s.x2 - size * Math.cos(angle - Math.PI / 7),
    s.y2 - size * Math.sin(angle - Math.PI / 7),
  );
  ctx.lineTo(
    s.x2 - size * Math.cos(angle + Math.PI / 7),
    s.y2 - size * Math.sin(angle + Math.PI / 7),
  );
  ctx.closePath();
  ctx.fill();
}

/** Dessine une forme (couleur/épaisseur déjà incluses dans la forme). */
export function drawShape(ctx: CanvasRenderingContext2D, s: Shape): void {
  ctx.lineWidth = s.width;
  ctx.strokeStyle = s.color;
  ctx.fillStyle = s.color;
  ctx.lineJoin = "round";
  ctx.lineCap = "round";

  switch (s.type) {
    case "rect":
      ctx.strokeRect(s.x, s.y, s.w, s.h);
      break;
    case "ellipse":
      ctx.beginPath();
      ctx.ellipse(s.x + s.w / 2, s.y + s.h / 2, s.w / 2, s.h / 2, 0, 0, Math.PI * 2);
      ctx.stroke();
      break;
    case "text":
      ctx.font = `600 ${s.size}px system-ui, sans-serif`;
      ctx.textBaseline = "top";
      ctx.fillText(s.text, s.x, s.y);
      break;
    case "arrow":
      ctx.beginPath();
      ctx.moveTo(s.x1, s.y1);
      ctx.lineTo(s.x2, s.y2);
      ctx.stroke();
      drawArrowHead(ctx, s);
      break;
  }
}

/** Redessine tout : image de fond puis formes (rendu idempotent). */
export function render(
  ctx: CanvasRenderingContext2D,
  image: CanvasImageSource | null,
  shapes: Shape[],
  width: number,
  height: number,
): void {
  ctx.clearRect(0, 0, width, height);
  if (image) ctx.drawImage(image, 0, 0, width, height);
  for (const s of shapes) drawShape(ctx, s);
}
```

- [ ] **Step 3 : Vérifier**

Run : `npx tsc --noEmit`
Expected : 0 erreur.

- [ ] **Step 4 : Commit**

```bash
git add src/lib/editor/shapes.ts src/lib/editor/draw.ts
git commit -m "feat(sp2a): modèle vectoriel et rendu canvas"
```

---

## Task 6 : Front — fenêtre éditeur (`EditorWindow.tsx`)

**Files:**
- Create: `src/windows/EditorWindow.tsx`

- [ ] **Step 1 : Créer le composant**

```tsx
// Fenêtre `editor` : éditeur d'annotation (SP2a).
//
// Comme l'`overlay`, la fenêtre est PRÉCHARGÉE (cachée) au démarrage : le
// composant se monte une fois. On (re)charge donc l'image à chaque ouverture via
// l'événement `editor-opened` émis par le backend.
import {
  useCallback,
  useEffect,
  useRef,
  useState,
  type PointerEvent as ReactPointerEvent,
} from "react";
import { convertFileSrc } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { copyEditedImage, hideEditor, saveEditedImage } from "../lib/tauri";
import { fireAndForget } from "../lib/async";
import {
  COLORS,
  WIDTHS,
  isDegenerate,
  makeShape,
  textSize,
  type Point,
  type Shape,
  type ToolId,
} from "../lib/editor/shapes";
import { render } from "../lib/editor/draw";

/** Profondeur maximale de l'historique Annuler/Rétablir. */
const UNDO_LIMIT = 50;

/** Coordonnées pointeur (CSS) → coordonnées NATIVES de l'image (canvas). */
function toNativePoint(canvas: HTMLCanvasElement, clientX: number, clientY: number): Point {
  const rect = canvas.getBoundingClientRect();
  return {
    x: (clientX - rect.left) * (canvas.width / rect.width),
    y: (clientY - rect.top) * (canvas.height / rect.height),
  };
}

/** Icônes des outils (traits SVG, sans dépendance). */
const TOOLS: { id: ToolId; label: string; d: string }[] = [
  { id: "arrow", label: "Flèche", d: "M5 19L19 5M11 5h8v8" },
  { id: "rect", label: "Rectangle", d: "M4 5h16v14H4z" },
  { id: "ellipse", label: "Ellipse", d: "M4 12a8 6 0 1 0 16 0 8 6 0 1 0-16 0" },
  { id: "text", label: "Texte", d: "M5 6h14M12 6v13M9 19h6" },
];

export default function EditorWindow() {
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const dragStart = useRef<Point | null>(null);
  // Empêche `onBlur` de re-valider après un `Entrée`/`Échap` (double dépôt).
  const ignoreBlur = useRef(false);

  const [image, setImage] = useState<HTMLImageElement | null>(null);
  const [shapes, setShapes] = useState<Shape[]>([]);
  const [past, setPast] = useState<Shape[][]>([]);
  const [future, setFuture] = useState<Shape[][]>([]);
  const [draft, setDraft] = useState<Shape | null>(null);
  const [tool, setTool] = useState<ToolId>("arrow");
  const [color, setColor] = useState<string>(COLORS[0]);
  const [width, setWidth] = useState<number>(WIDTHS[0]);
  const [text, setText] = useState<{ x: number; y: number; value: string } | null>(null);
  const [saved, setSaved] = useState("");

  const imgW = image?.naturalWidth ?? 0;
  const imgH = image?.naturalHeight ?? 0;

  // Chargement de l'image à chaque ouverture.
  useEffect(() => {
    const unlisten = listen<string>("editor-opened", (event) => {
      const img = new Image();
      img.onload = () => {
        const canvas = canvasRef.current;
        if (canvas) {
          canvas.width = img.naturalWidth;
          canvas.height = img.naturalHeight;
        }
        setImage(img);
        setShapes([]);
        setPast([]);
        setFuture([]);
        setDraft(null);
        setText(null);
        setSaved("");
      };
      img.src = convertFileSrc(event.payload);
    });
    return () => {
      fireAndForget(unlisten.then((off) => off()));
    };
  }, []);

  // Rendu : image + formes validées + forme en cours.
  useEffect(() => {
    const canvas = canvasRef.current;
    const ctx = canvas?.getContext("2d");
    if (!canvas || !ctx) return;
    render(ctx, image, draft ? [...shapes, draft] : shapes, canvas.width, canvas.height);
  }, [image, shapes, draft]);

  const commit = useCallback(
    (shape: Shape) => {
      setPast((prev) => [...prev, shapes].slice(-UNDO_LIMIT));
      setFuture([]);
      setShapes((prev) => [...prev, shape]);
    },
    [shapes],
  );

  const undo = useCallback(() => {
    if (past.length === 0) return;
    const previous = past[past.length - 1];
    setPast(past.slice(0, -1));
    setFuture([...future, shapes]);
    setShapes(previous);
  }, [past, future, shapes]);

  const redo = useCallback(() => {
    if (future.length === 0) return;
    const next = future[future.length - 1];
    setFuture(future.slice(0, -1));
    setPast([...past, shapes]);
    setShapes(next);
  }, [past, future, shapes]);

  const onPointerDown = useCallback(
    (e: ReactPointerEvent<HTMLCanvasElement>) => {
      if (!image) return;
      const p = toNativePoint(e.currentTarget, e.clientX, e.clientY);
      if (tool === "text") {
        setText({ x: p.x, y: p.y, value: "" });
        return;
      }
      e.currentTarget.setPointerCapture(e.pointerId);
      dragStart.current = p;
      setDraft(makeShape(tool, color, width, p, p));
    },
    [image, tool, color, width],
  );

  const onPointerMove = useCallback(
    (e: ReactPointerEvent<HTMLCanvasElement>) => {
      if (!dragStart.current) return;
      const p = toNativePoint(e.currentTarget, e.clientX, e.clientY);
      setDraft(makeShape(tool, color, width, dragStart.current, p));
    },
    [tool, color, width],
  );

  const onPointerUp = useCallback(
    (e: ReactPointerEvent<HTMLCanvasElement>) => {
      if (!dragStart.current) return;
      const p = toNativePoint(e.currentTarget, e.clientX, e.clientY);
      const shape = makeShape(tool, color, width, dragStart.current, p);
      dragStart.current = null;
      setDraft(null);
      if (!isDegenerate(shape)) commit(shape);
    },
    [tool, color, width, commit],
  );

  const commitText = useCallback(() => {
    if (!text) return;
    const value = text.value.trim();
    if (value) {
      commit({
        type: "text",
        color,
        width,
        x: text.x,
        y: text.y,
        text: value,
        size: textSize(width),
      });
    }
    setText(null);
  }, [text, color, width, commit]);

  // Raccourcis : Ctrl+Z / Ctrl+Y / Échap.
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (text) return; // le champ texte gère ses propres touches
      const key = e.key.toLowerCase();
      if (e.ctrlKey && key === "z" && !e.shiftKey) {
        e.preventDefault();
        undo();
      } else if (e.ctrlKey && (key === "y" || (key === "z" && e.shiftKey))) {
        e.preventDefault();
        redo();
      } else if (e.key === "Escape") {
        fireAndForget(hideEditor());
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [text, undo, redo]);

  const toPngBytes = useCallback(async (): Promise<Uint8Array> => {
    const canvas = canvasRef.current;
    if (!canvas) throw new Error("Canvas indisponible.");
    const blob = await new Promise<Blob>((resolve) =>
      canvas.toBlob((b) => resolve(b as Blob), "image/png"),
    );
    return new Uint8Array(await blob.arrayBuffer());
  }, []);

  const onCopy = useCallback(async () => {
    try {
      await copyEditedImage(await toPngBytes());
      setSaved("Copié ✓");
    } catch (e) {
      setSaved(`Échec : ${e}`);
    }
  }, [toPngBytes]);

  const onSave = useCallback(async () => {
    try {
      const dest = await saveEditedImage(await toPngBytes());
      const name = dest.split(/[\\/]/).pop() ?? dest;
      setSaved(`Enregistré ✓ ${name}`);
    } catch (e) {
      setSaved(`Échec : ${e}`);
    }
  }, [toPngBytes]);

  return (
    <div className="flex h-screen flex-col bg-canvas text-ink">
      {/* Barre d'outils */}
      <div className="flex flex-wrap items-center gap-2 border-b border-line bg-surface px-3 py-2">
        {TOOLS.map((t) => (
          <button
            key={t.id}
            type="button"
            title={t.label}
            aria-label={t.label}
            aria-pressed={tool === t.id}
            onClick={() => setTool(t.id)}
            className={`flex h-8 w-8 items-center justify-center rounded-lg border transition ${
              tool === t.id
                ? "border-accent/45 bg-accent/15 text-accent"
                : "border-line bg-white/5 text-muted hover:bg-white/10"
            }`}
          >
            <svg
              viewBox="0 0 24 24"
              className="h-4 w-4"
              fill="none"
              stroke="currentColor"
              strokeWidth={1.6}
              strokeLinecap="round"
              strokeLinejoin="round"
            >
              <path d={t.d} />
            </svg>
          </button>
        ))}

        <span className="mx-1 h-6 w-px bg-line" />

        {COLORS.map((c) => (
          <button
            key={c}
            type="button"
            title={`Couleur ${c}`}
            aria-label={`Couleur ${c}`}
            aria-pressed={color === c}
            onClick={() => setColor(c)}
            style={{ background: c }}
            className={`h-5 w-5 rounded-md border-2 transition ${
              color === c ? "border-white" : "border-white/20"
            }`}
          />
        ))}

        <span className="mx-1 h-6 w-px bg-line" />

        {WIDTHS.map((w) => (
          <button
            key={w}
            type="button"
            title={`Épaisseur ${w}`}
            aria-label={`Épaisseur ${w}`}
            aria-pressed={width === w}
            onClick={() => setWidth(w)}
            className={`flex h-8 w-8 items-center justify-center rounded-lg border transition ${
              width === w
                ? "border-accent/45 bg-accent/15"
                : "border-line bg-white/5 hover:bg-white/10"
            }`}
          >
            <span className="rounded-full bg-ink" style={{ width: w * 3, height: w * 3 }} />
          </button>
        ))}

        <span className="mx-1 h-6 w-px bg-line" />

        <button
          type="button"
          onClick={undo}
          disabled={past.length === 0}
          aria-label="Annuler"
          title="Annuler (Ctrl+Z)"
          className="flex h-8 w-8 items-center justify-center rounded-lg border border-line bg-white/5 text-muted transition hover:bg-white/10 disabled:opacity-40"
        >
          <svg
            viewBox="0 0 24 24"
            className="h-4 w-4"
            fill="none"
            stroke="currentColor"
            strokeWidth={1.6}
            strokeLinecap="round"
            strokeLinejoin="round"
          >
            <polyline points="9 7 4 12 9 17" />
            <path d="M4 12h11a5 5 0 0 1 0 10h-2" />
          </svg>
        </button>
        <button
          type="button"
          onClick={redo}
          disabled={future.length === 0}
          aria-label="Rétablir"
          title="Rétablir (Ctrl+Y)"
          className="flex h-8 w-8 items-center justify-center rounded-lg border border-line bg-white/5 text-muted transition hover:bg-white/10 disabled:opacity-40"
        >
          <svg
            viewBox="0 0 24 24"
            className="h-4 w-4"
            fill="none"
            stroke="currentColor"
            strokeWidth={1.6}
            strokeLinecap="round"
            strokeLinejoin="round"
          >
            <polyline points="15 7 20 12 15 17" />
            <path d="M20 12H9a5 5 0 0 0 0 10h2" />
          </svg>
        </button>
      </div>

      {/* Zone canvas (damier discret comme la maquette) */}
      <div className="flex flex-1 items-center justify-center overflow-hidden bg-canvas p-4 [background-image:repeating-conic-gradient(#0f1218_0%_25%,#131722_0%_50%)] [background-size:22px_22px]">
        <div className="relative inline-block max-h-full max-w-full">
          <canvas
            ref={canvasRef}
            onPointerDown={onPointerDown}
            onPointerMove={onPointerMove}
            onPointerUp={onPointerUp}
            className={`block max-h-full max-w-full rounded-md border border-line shadow-2xl ${
              image ? "" : "hidden"
            }`}
            style={{ cursor: tool === "text" ? "text" : "crosshair", touchAction: "none" }}
          />
          {!image && <span className="text-muted">Chargement…</span>}
          {text && (
            <input
              autoFocus
              value={text.value}
              onChange={(e) => setText({ ...text, value: e.target.value })}
              onKeyDown={(e) => {
                if (e.key === "Enter") {
                  ignoreBlur.current = true;
                  commitText();
                } else if (e.key === "Escape") {
                  ignoreBlur.current = true;
                  setText(null);
                }
              }}
              onBlur={() => {
                if (ignoreBlur.current) {
                  ignoreBlur.current = false;
                  return;
                }
                commitText();
              }}
              className="absolute min-w-24 border-none bg-transparent font-semibold outline-none"
              style={{
                left: `${(text.x / imgW) * 100}%`,
                top: `${(text.y / imgH) * 100}%`,
                color,
                fontSize: textSize(width),
                textShadow: "0 1px 3px rgba(0,0,0,.6)",
              }}
            />
          )}
        </div>
      </div>

      {/* Pied de page */}
      <div className="flex items-center justify-between border-t border-line bg-surface px-3 py-2 text-[11px] text-muted">
        <span>{imgW > 0 ? `${imgW} × ${imgH}` : "Aucune image"}</span>
        <div className="flex items-center gap-2">
          {saved && <span className="mr-1 text-success">{saved}</span>}
          <button
            type="button"
            onClick={() => fireAndForget(hideEditor())}
            className="rounded-[10px] border border-line bg-white/5 px-3 py-1.5 text-[12px] font-semibold text-ink transition hover:bg-white/10"
          >
            Fermer
          </button>
          <button
            type="button"
            onClick={() => fireAndForget(onCopy())}
            disabled={!image}
            className="rounded-[10px] border border-line bg-white/5 px-3 py-1.5 text-[12px] font-semibold text-ink transition hover:bg-white/10 disabled:opacity-40"
          >
            Copier
          </button>
          <button
            type="button"
            onClick={() => fireAndForget(onSave())}
            disabled={!image}
            className="rounded-[10px] bg-accent px-3 py-1.5 text-[12px] font-semibold text-canvas transition hover:brightness-110 disabled:opacity-40"
          >
            Enregistrer
          </button>
        </div>
      </div>
    </div>
  );
}
```

- [ ] **Step 2 : Vérifier**

Run : `npx tsc --noEmit`
Expected : 0 erreur.

- [ ] **Step 3 : Commit**

```bash
git add src/windows/EditorWindow.tsx
git commit -m "feat(sp2a): composant EditorWindow (outils, undo/redo, export)"
```

---

## Task 7 : Front — branchement (routage + bouton « Annoter »)

**Files:**
- Modify: `src/main.tsx`
- Modify: `src/windows/PreviewWindow.tsx`

- [ ] **Step 1 : Router la fenêtre `editor`**

Dans `src/main.tsx`, ajouter l'import après les autres `windows` :

```tsx
import EditorWindow from "./windows/EditorWindow";
```

Puis, dans le rendu conditionnel, intercaler la branche `editor` :

```tsx
    {label === "preview" ? (
      <PreviewWindow />
    ) : label === "overlay" ? (
      <OverlayWindow />
    ) : label === "floating-bar" ? (
      <FloatingBarWindow />
    ) : label === "editor" ? (
      <EditorWindow />
    ) : (
      <MainWindow />
    )}
```

- [ ] **Step 2 : Câbler le bouton « Annoter »**

Dans `src/windows/PreviewWindow.tsx`, modifier la ligne d'import :

```tsx
import { hidePreview, openEditor, saveCapture, type CaptureResult } from "../lib/tauri";
```

Ajouter le gestionnaire juste après `onSave` (avant `if (!capture) return null;`) :

```tsx
  // Ouvre l'éditeur d'annotation. `open_editor` masque lui-même l'aperçu.
  const onAnnotate = useCallback(() => {
    if (!capture) return;
    fireAndForget(openEditor(capture.path));
  }, [capture]);
```

Remplacer le bouton « Annoter » désactivé par :

```tsx
        <button
          type="button"
          onClick={onAnnotate}
          className="rounded-[10px] border border-white/15 bg-white/5 px-3 py-1.5 text-[12px] font-semibold text-ink transition hover:bg-white/10 active:scale-[0.98]"
        >
          Annoter
        </button>
```

- [ ] **Step 3 : Vérifier**

Run : `npx tsc --noEmit`
Expected : 0 erreur.

- [ ] **Step 4 : Commit**

```bash
git add src/main.tsx src/windows/PreviewWindow.tsx
git commit -m "feat(sp2a): route editor + bouton Annoter de l'aperçu"
```

---

## Task 8 : Vérification finale (Windows)

**Files:** aucun (vérification).

- [ ] **Step 1 : Tests Rust + build**

Run (PowerShell, dans `src-tauri`) :
```
cargo test
cargo clippy -- -D warnings
```
Expected : tests OK, aucun avertissement Clippy.

- [ ] **Step 2 : Front + app**

Run (PowerShell, racine du projet) :
```
npx tsc --noEmit
npm run tauri dev
```
Expected : 0 erreur TS, l'app démarre, aucune erreur console.

- [ ] **Step 3 : Scénario manuel**

1. Déclenche une capture d'écran (raccourci ou Accueil) → l'aperçu apparaît.
2. Clique **« Annoter »** → la fenêtre **Éditeur** s'ouvre (barre de titre Windows sombre), l'image s'affiche, l'aperçu disparaît.
3. Dessine une **flèche**, un **rectangle**, une **ellipse** ; change de **couleur** et d'**épaisseur** entre chaque.
4. Outil **Texte** : clique, saisis « Test », `Entrée` → le texte apparaît ; refais avec `Échap` → rien n'est ajouté.
5. `Ctrl+Z` plusieurs fois puis `Ctrl+Y` : les formes disparaissent puis reviennent dans le bon ordre.
6. **Copier** → coller dans Paint : l'image contient les annotations, aux bonnes couleurs (vérifie qu'il n'y a **pas d'inversion rouge/bleu**).
7. **Enregistrer** → le toast affiche `Enregistré ✓ <nom>` ; ouvre le fichier depuis `settings.save_dir` : format respecté (PNG/JPEG/WebP selon les réglages), annotations présentes.
8. **Fermer**, puis relance « Annoter » sur une nouvelle capture : le canvas repart **vide** (pas d'annotations résiduelles).
9. Réduis/agrandis la fenêtre : l'image reste proportionnée et le dessin reste aligné (mapping pointeur correct).

- [ ] **Step 4 : Ouvrir la PR**

```bash
git push -u origin feat/sp2a-editor
gh pr create --base main --head feat/sp2a-editor \
  --title "feat(sp2a): éditeur d'annotation v1" \
  --body "Implémente SP2a (spec 2026-12-02). Fenêtre editor, outils Flèche/Rectangle/Ellipse/Texte, couleur & épaisseur, undo/redo, Copier & Enregistrer. Vérifié : cargo test + tsc + scénario manuel."
```

---

## Couverture de la spec (auto-revue)

| Exigence de la spec | Tâche |
|---|---|
| Fenêtre `editor` native + thème sombre | Task 2 |
| Événement `editor-opened` (émis avant `show`) | Task 2 |
| Rendu canvas + modèle vectoriel (`shapes`) | Tasks 5, 6 |
| Outils Flèche/Rectangle/Ellipse/Texte | Tasks 5, 6 |
| Couleur (5) + épaisseur (2/4/6) | Tasks 5, 6 |
| Annuler/Rétablir (Ctrl+Z/Y) | Task 6 |
| Pont binaire `Uint8Array` → `InvokeBody::Raw` | Tasks 3, 4, 6 |
| Copier via `clipboard::copy_image` (swap R↔B) | Tasks 1, 3 |
| Enregistrer via `storage::encode` + `settings.format` | Tasks 3, 6 |
| Bouton « Annoter » de l'aperçu câblé | Task 7 |
| Routage `main.tsx` | Task 7 |
| Hors périmètre SP2b (Stylo/Recadrage/zoom) | non implémenté — volontaire |
