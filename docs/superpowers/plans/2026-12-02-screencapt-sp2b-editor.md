# ScreenCapt — SP2b (Éditeur v2 : Stylo, Recadrage, Zoom) — Plan d'implémentation

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Étendre l'éditeur d'annotation (SP2a) avec un stylo libre, un recadrage à poignées et un zoom ancré au curseur, sans toucher au backend Rust.

**Architecture:** On généralise l'état de l'éditeur en instantanés `{ image, width, height, shapes }` (historique annuler/rétablir), on ajoute trois modules **purs** (`history.ts`, `view.ts`, `crop.ts`) et on étend `shapes.ts` / `draw.ts`. Le zoom est **purement présentatif** (taille CSS du canvas) : `toNativePoint` et `render` restent inchangés.

**Tech Stack:** React 19, TypeScript ~6.0, Vite 8, Tailwind CSS 4, Tauri 2 (front uniquement ; le backend Rust n'est pas modifié).

**Référence spec :** `docs/superpowers/specs/2026-12-02-screencapt-sp2b-editor-design.md`

---

## Contraintes du projet (à respecter)

- **Pas de runner de test front** (Vitest non ajouté, YAGNI, décision consignée dans la spec SP2a). Garde-fou automatisé = `npx tsc --noEmit` (fonctionne sous **WSL**). Vérification fonctionnelle = **contrôle manuel** dans `npm run tauri dev` (**PowerShell Windows**).
- **Aucune modification Rust** dans ce plan.
- Commentaires et messages de commit **en français**, comme le reste du code.
- Commits fréquents : un par tâche.

---

## Structure des fichiers

| Fichier | Nature | Responsabilité |
|---|---|---|
| `src/lib/editor/history.ts` | **créer** | `EditorState`, `History`, `init/push/undo/redo` (instantanés). |
| `src/lib/editor/shapes.ts` | modifier | `PolylineShape`, `ToolId` étendu, `makePolyline`, `translateShape(s)`, `shapeBBox`, `isDegenerate` (polyligne). |
| `src/lib/editor/draw.ts` | modifier | Rendu du stylo (courbes lissées). |
| `src/lib/editor/view.ts` | **créer** | Zoom/pan purs (`fitView`, `zoomAroundCursor`, `clampPan`, `clampZoom`). |
| `src/lib/editor/crop.ts` | **créer** | Géométrie du recadrage + `cropImage` + `moveCropRect`. |
| `src/windows/EditorWindow.tsx` | modifier | Orchestration : historique, stylo, zoom/main, recadrage, UI. |

---

## Task 1 : `history.ts` — historique par instantanés

**Files:**
- Create: `src/lib/editor/history.ts`

- [ ] **Step 1 : Écrire le module**

```ts
// Historique Annuler/Rétablir de l'éditeur (SP2b).
//
// L'état est un INSTANTANÉ complet : image + annotations. Cela permet au
// recadrage (qui change l'image de base) d'être annulable par le MÊME mécanisme
// que la pose d'une forme — sans journal de commandes.
import type { Shape } from "./shapes";

/** Instantané complet de l'éditeur. */
export interface EditorState {
  /** Image de fond : `HTMLImageElement` au chargement, `ImageBitmap` après recadrage. */
  image: CanvasImageSource | null;
  /** Largeur native (px). */
  width: number;
  /** Hauteur native (px). */
  height: number;
  /** Annotations, en coordonnées natives. */
  shapes: Shape[];
}

export interface History {
  present: EditorState;
  past: EditorState[];
  future: EditorState[];
}

/** Profondeur maximale de l'historique. */
export const UNDO_LIMIT = 50;

/** Historique initial (aucun passé, aucun futur). */
export function initHistory(state: EditorState): History {
  return { present: state, past: [], future: [] };
}

/**
 * Empile un nouvel état :
 * - l'état courant part dans `past` (borné à `UNDO_LIMIT`) ;
 * - `future` est vidé (une nouvelle action invalide le « rétablir »).
 */
export function pushHistory(h: History, next: EditorState): History {
  return {
    present: next,
    past: [...h.past, h.present].slice(-UNDO_LIMIT),
    future: [],
  };
}

/** Annule : l'état courant part dans `future`, on dépile `past`. */
export function undo(h: History): History {
  if (h.past.length === 0) return h;
  const previous = h.past[h.past.length - 1];
  return {
    present: previous,
    past: h.past.slice(0, -1),
    future: [...h.future, h.present],
  };
}

/** Rétablit : l'état courant part dans `past`, on dépile `future`. */
export function redo(h: History): History {
  if (h.future.length === 0) return h;
  const next = h.future[h.future.length - 1];
  return {
    present: next,
    past: [...h.past, h.present].slice(-UNDO_LIMIT),
    future: h.future.slice(0, -1),
  };
}
```

- [ ] **Step 2 : Vérifier la compilation**

Run: `npx tsc --noEmit`
Expected: PASS (0 erreur). Le fichier n'est encore importé nulle part, mais `tsc` le couvre.

- [ ] **Step 3 : Commit**

```bash
git add src/lib/editor/history.ts
git commit -m "feat(sp2b): historique par instantanes (image + formes)"
```

---

## Task 2 : `shapes.ts` — polyligne, outils étendus, géométrie

**Files:**
- Modify: `src/lib/editor/shapes.ts`

- [ ] **Step 1 : Étendre le type d'outil**

Remplacer la ligne :

```ts
export type ToolId = "arrow" | "rect" | "ellipse";
```

par :

```ts
/** Outils « à deux points » (glisser du point A au point B). */
export type TwoPointTool = "arrow" | "rect" | "ellipse";
/** Tous les outils (dessin + navigation). */
export type ToolId = TwoPointTool | "pen" | "hand";
```

- [ ] **Step 2 : Ajouter la forme « polyligne »**

Après `export interface EllipseShape … }`, insérer :

```ts
/** Tracé main levée : suite de points (coordonnées natives), lissée au rendu. */
export interface PolylineShape extends Base {
  type: "polyline";
  points: Point[];
}
```

Puis remplacer la ligne :

```ts
export type Shape = ArrowShape | RectShape | EllipseShape;
```

par :

```ts
export type Shape = ArrowShape | RectShape | EllipseShape | PolylineShape;
```

- [ ] **Step 3 : Contraindre `makeShape` aux outils à deux points**

Remplacer la signature :

```ts
export function makeShape(tool: ToolId, color: string, width: number, a: Point, b: Point): Shape {
```

par :

```ts
export function makeShape(tool: TwoPointTool, color: string, width: number, a: Point, b: Point): Shape {
```

- [ ] **Step 4 : Ajouter `makePolyline`, `translateShape(s)`, `shapeBBox`**

Ajouter à la fin du fichier :

```ts
/** Construit une polyligne (stylo). */
export function makePolyline(color: string, width: number, points: Point[]): PolylineShape {
  return { type: "polyline", color, width, points };
}

/** Décale une forme de (dx, dy) — coordonnées natives. */
export function translateShape(s: Shape, dx: number, dy: number): Shape {
  switch (s.type) {
    case "arrow":
      return { ...s, x1: s.x1 + dx, y1: s.y1 + dy, x2: s.x2 + dx, y2: s.y2 + dy };
    case "rect":
    case "ellipse":
      return { ...s, x: s.x + dx, y: s.y + dy };
    case "polyline":
      return { ...s, points: s.points.map((p) => ({ x: p.x + dx, y: p.y + dy })) };
  }
}

/** Décale une liste de formes. */
export function translateShapes(shapes: Shape[], dx: number, dy: number): Shape[] {
  return shapes.map((s) => translateShape(s, dx, dy));
}

/** Boîte englobante d'une forme (coordonnées natives). */
export function shapeBBox(s: Shape): { x: number; y: number; w: number; h: number } {
  switch (s.type) {
    case "arrow": {
      const x = Math.min(s.x1, s.x2);
      const y = Math.min(s.y1, s.y2);
      return { x, y, w: Math.abs(s.x2 - s.x1), h: Math.abs(s.y2 - s.y1) };
    }
    case "rect":
    case "ellipse":
      return { x: s.x, y: s.y, w: s.w, h: s.h };
    case "polyline": {
      const xs = s.points.map((p) => p.x);
      const ys = s.points.map((p) => p.y);
      const x = Math.min(...xs);
      const y = Math.min(...ys);
      return { x, y, w: Math.max(...xs) - x, h: Math.max(...ys) - y };
    }
  }
}
```

- [ ] **Step 5 : Étendre `isDegenerate` à la polyligne**

Remplacer le corps de `isDegenerate` par :

```ts
export function isDegenerate(s: Shape): boolean {
  switch (s.type) {
    case "arrow":
      return Math.hypot(s.x2 - s.x1, s.y2 - s.y1) < 4;
    case "rect":
    case "ellipse":
      return s.w < 3 || s.h < 3;
    case "polyline": {
      if (s.points.length < 2) return true;
      let len = 0;
      for (let i = 1; i < s.points.length; i++) {
        len += Math.hypot(
          s.points[i].x - s.points[i - 1].x,
          s.points[i].y - s.points[i - 1].y,
        );
      }
      return len < 4;
    }
  }
}
```

- [ ] **Step 6 : Vérifier**

Run: `npx tsc --noEmit`
Expected: PASS. (`EditorWindow.tsx` appelle encore `makeShape(tool, …)` avec `tool: ToolId` → **erreur attendue** ici : « `ToolId` n'est pas assignable à `TwoPointTool` ». Elle sera corrigée en **Task 6**. Pour valider cette tâche seule, exécuter plutôt `npx tsc --noEmit src/lib/editor/shapes.ts` ou accepter l'erreur connue et poursuivre.)

> **Note :** à cause de ce changement de signature, `EditorWindow.tsx` cesse de compiler jusqu'à la Task 6. C'est normal : l'ordre est « modules purs d'abord, puis réintégration ». Si tu veux un état toujours vert, exécute la Task 2 et la Task 6 dans la même session.

- [ ] **Step 7 : Commit**

```bash
git add src/lib/editor/shapes.ts
git commit -m "feat(sp2b): polyligne + outils stylo/main, translateShape(s), shapeBBox"
```

---

## Task 3 : `draw.ts` — rendu du stylo lissé

**Files:**
- Modify: `src/lib/editor/draw.ts`

- [ ] **Step 1 : Ajouter le dessin de la polyligne**

Après la fonction `drawArrowHead`, insérer :

```ts
/** Tracé main levée : courbes quadratiques passant par les milieux de segments. */
function drawPolyline(ctx: CanvasRenderingContext2D, s: Extract<Shape, { type: "polyline" }>): void {
  const p = s.points;
  if (p.length === 0) return;
  if (p.length === 1) {
    // Point isolé : petit disque plein.
    ctx.beginPath();
    ctx.arc(p[0].x, p[0].y, s.width / 2, 0, Math.PI * 2);
    ctx.fill();
    return;
  }
  ctx.beginPath();
  ctx.moveTo(p[0].x, p[0].y);
  for (let i = 1; i < p.length - 1; i++) {
    const mx = (p[i].x + p[i + 1].x) / 2;
    const my = (p[i].y + p[i + 1].y) / 2;
    ctx.quadraticCurveTo(p[i].x, p[i].y, mx, my);
  }
  const last = p[p.length - 1];
  ctx.lineTo(last.x, last.y);
  ctx.stroke();
}
```

- [ ] **Step 2 : Brancher le cas dans `drawShape`**

Dans le `switch (s.type)` de `drawShape`, après le cas `"arrow"`, ajouter :

```ts
    case "polyline":
      drawPolyline(ctx, s);
      break;
```

(Le `switch` devient exhaustif sur les 4 types.)

- [ ] **Step 3 : Vérifier**

Run: `npx tsc --noEmit`
Expected: erreur **uniquement** celle de `EditorWindow.tsx` (Task 6). Aucune erreur dans `draw.ts`.

- [ ] **Step 4 : Commit**

```bash
git add src/lib/editor/draw.ts
git commit -m "feat(sp2b): rendu du stylo (courbes lissees)"
```

---

## Task 4 : `view.ts` — zoom & déplacement (pur)

**Files:**
- Create: `src/lib/editor/view.ts`

- [ ] **Step 1 : Écrire le module**

```ts
// Zoom & déplacement (SP2b) — logique PURE, aucune dépendance au DOM.
//
// Repère du pan : l'image est centrée dans la zone ; `panX`/`panY` expriment le
// décalage de son centre par rapport au centre de la zone (px CSS).
import type { Point } from "./shapes";

export const MIN_ZOOM = 0.1; // 10 %
export const MAX_ZOOM = 8; // 800 %
/** Facteur multiplicatif par cran de molette. */
export const ZOOM_STEP = 1.1;

export interface View {
  /** Échelle (1 = 100 %). */
  zoom: number;
  panX: number;
  panY: number;
}

export function clampZoom(zoom: number): number {
  return Math.min(MAX_ZOOM, Math.max(MIN_ZOOM, zoom));
}

/**
 * Vue « Ajuster » : l'image entière tient dans la zone (marge `padding`).
 * Ne grossit jamais au-delà de 100 % (une petite capture reste nette).
 */
export function fitView(vw: number, vh: number, iw: number, ih: number, padding = 16): View {
  if (iw <= 0 || ih <= 0 || vw <= 0 || vh <= 0) return { zoom: 1, panX: 0, panY: 0 };
  const zoom = Math.min(1, (vw - 2 * padding) / iw, (vh - 2 * padding) / ih);
  return { zoom: clampZoom(zoom), panX: 0, panY: 0 };
}

/**
 * Zoom « ancré sous le curseur » : le point de l'image situé sous le curseur
 * reste immobile à l'écran. `cursor` est donné **relativement au centre** de la
 * zone (voir l'appelant).
 */
export function zoomAroundCursor(
  v: View,
  nextZoom: number,
  cursor: Point,
  vw: number,
  vh: number,
  iw: number,
  ih: number,
): View {
  const zoom = clampZoom(nextZoom);
  // Point image (px natifs) actuellement sous le curseur.
  const px = (cursor.x - v.panX) / v.zoom;
  const py = (cursor.y - v.panY) / v.zoom;
  // On veut le retrouver au même endroit : pan' = curseur - point * zoom'.
  const moved: View = { zoom, panX: cursor.x - px * zoom, panY: cursor.y - py * zoom };
  return clampPan(moved, vw, vh, iw, ih);
}

/**
 * Borne le déplacement :
 * - image plus petite que la zone → centrée (pan 0) ;
 * - sinon → on peut atteindre les deux bords.
 */
export function clampPan(v: View, vw: number, vh: number, iw: number, ih: number): View {
  const contentW = iw * v.zoom;
  const contentH = ih * v.zoom;
  const maxX = Math.max(0, (contentW - vw) / 2);
  const maxY = Math.max(0, (contentH - vh) / 2);
  return {
    zoom: v.zoom,
    panX: Math.min(maxX, Math.max(-maxX, v.panX)),
    panY: Math.min(maxY, Math.max(-maxY, v.panY)),
  };
}
```

- [ ] **Step 2 : Vérifier**

Run: `npx tsc --noEmit`
Expected: 0 erreur dans `view.ts`.

- [ ] **Step 3 : Commit**

```bash
git add src/lib/editor/view.ts
git commit -m "feat(sp2b): zoom/pan purs (fitView, ancrage curseur, bornes)"
```

---

## Task 5 : `crop.ts` — géométrie du recadrage + découpe

**Files:**
- Create: `src/lib/editor/crop.ts`

- [ ] **Step 1 : Écrire le module**

```ts
// Recadrage (SP2b) : géométrie pure + production de la nouvelle image.
import { shapeBBox, translateShapes, type Point, type Shape } from "./shapes";

export interface CropRect {
  x: number;
  y: number;
  w: number;
  h: number;
}

/** Poignée active lors d'un glisser de recadrage. */
export type CropHandle = "move" | "n" | "s" | "e" | "w" | "nw" | "ne" | "sw" | "se";

/** Taille minimale d'un cadre (px natifs). */
export const MIN_CROP = 16;

/** Cadre initial : toute l'image. */
export function defaultCropRect(iw: number, ih: number): CropRect {
  return { x: 0, y: 0, w: iw, h: ih };
}

/** Borne un cadre dans l'image et impose une taille minimale `min`. */
export function clampCropRect(r: CropRect, iw: number, ih: number, min = MIN_CROP): CropRect {
  const w = Math.max(min, Math.min(r.w, iw));
  const h = Math.max(min, Math.min(r.h, ih));
  const x = Math.max(0, Math.min(r.x, iw - w));
  const y = Math.max(0, Math.min(r.y, ih - h));
  return { x, y, w, h };
}

/** Quelle poignée le point `p` (natif) touche-t-il ? `tol` = tolérance native. */
export function cropHit(rect: CropRect, p: Point, tol: number): CropHandle | null {
  const nearL = Math.abs(p.x - rect.x) <= tol;
  const nearR = Math.abs(p.x - (rect.x + rect.w)) <= tol;
  const nearT = Math.abs(p.y - rect.y) <= tol;
  const nearB = Math.abs(p.y - (rect.y + rect.h)) <= tol;
  const inX = p.x >= rect.x - tol && p.x <= rect.x + rect.w + tol;
  const inY = p.y >= rect.y - tol && p.y <= rect.y + rect.h + tol;
  if (!inX || !inY) return null;
  const v = nearT ? "n" : nearB ? "s" : "";
  const h = nearL ? "w" : nearR ? "e" : "";
  if (v || h) return (v + h) as CropHandle;
  const inside =
    p.x > rect.x && p.x < rect.x + rect.w && p.y > rect.y && p.y < rect.y + rect.h;
  return inside ? "move" : null;
}

/**
 * Applique un déplacement/redimensionnement de cadre. `dx`/`dy` sont des
 * déplacements **depuis le cadre de départ** ; `start` est ce cadre de départ.
 */
export function moveCropRect(
  start: CropRect,
  mode: CropHandle,
  dx: number,
  dy: number,
  iw: number,
  ih: number,
  min = MIN_CROP,
): CropRect {
  let { x, y, w, h } = start;
  if (mode === "move") {
    x += dx;
    y += dy;
  } else {
    if (mode.includes("w")) {
      const nx = x + dx;
      w += x - nx;
      x = nx;
    }
    if (mode.includes("e")) w += dx;
    if (mode.includes("n")) {
      const ny = y + dy;
      h += y - ny;
      y = ny;
    }
    if (mode.includes("s")) h += dy;
  }
  // Normalise les dimensions négatives (poignée franchie).
  if (w < 0) {
    x += w;
    w = -w;
  }
  if (h < 0) {
    y += h;
    h = -h;
  }
  return clampCropRect({ x, y, w, h }, iw, ih, min);
}

/**
 * Décale les annotations après recadrage (`-x`, `-y`) et retire celles dont la
 * boîte englobante n'intersecte plus le cadre. Les formes à cheval sur le bord
 * sont conservées (le canvas les rognera au rendu).
 */
export function cropShapes(shapes: Shape[], r: CropRect): Shape[] {
  return translateShapes(shapes, -r.x, -r.y).filter((s) => {
    const b = shapeBBox(s);
    return b.x + b.w > 0 && b.y + b.h > 0 && b.x < r.w && b.y < r.h;
  });
}

/** Découpe réellement l'image (repli canvas si `createImageBitmap` échoue). */
export async function cropImage(
  source: CanvasImageSource,
  r: CropRect,
): Promise<{ source: CanvasImageSource; width: number; height: number }> {
  const x = Math.round(r.x);
  const y = Math.round(r.y);
  const w = Math.round(r.w);
  const h = Math.round(r.h);
  if (typeof createImageBitmap === "function") {
    try {
      const bitmap = await createImageBitmap(source as ImageBitmapSource, x, y, w, h);
      return { source: bitmap, width: w, height: h };
    } catch {
      // repli ci-dessous
    }
  }
  const canvas = document.createElement("canvas");
  canvas.width = w;
  canvas.height = h;
  const ctx = canvas.getContext("2d");
  if (!ctx) throw new Error("Canvas 2D indisponible.");
  ctx.drawImage(source, x, y, w, h, 0, 0, w, h);
  return { source: canvas, width: w, height: h };
}
```

- [ ] **Step 2 : Vérifier**

Run: `npx tsc --noEmit`
Expected: 0 erreur dans `crop.ts`.

- [ ] **Step 3 : Commit**

```bash
git add src/lib/editor/crop.ts
git commit -m "feat(sp2b): geometrie du recadrage + cropImage"
```

---

## Task 6 : `EditorWindow.tsx` — réintégration (état, stylo, zoom, recadrage, UI)

**Files:**
- Modify (remplacement complet) : `src/windows/EditorWindow.tsx`

> Cette tâche est la plus grosse : le composant est refondu autour de l'historique par instantanés, du zoom et du recadrage. On fournit **le fichier complet** pour éviter toute ambiguïté sur les éditions partielles.

- [ ] **Step 1 : Remplacer tout le contenu de `src/windows/EditorWindow.tsx` par :**

```tsx
// Fenêtre `editor` : éditeur d'annotation (SP2a + SP2b : stylo, recadrage,
// zoom/déplacement).
//
// Comme l'`overlay`, la fenêtre est PRÉCHARGÉE (cachée) au démarrage : le
// composant se monte une fois. On (re)charge donc l'image à chaque ouverture via
// l'événement `editor-opened` émis par le backend.
//
// Le zoom est PUREMENT PRÉSENTATIF : la taille CSS du canvas vaut
// `largeur native × zoom` ; `toNativePoint` et le rendu travaillent toujours en
// coordonnées NATIVES. La netteté de l'export est donc préservée.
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
  makePolyline,
  makeShape,
  type Point,
  type Shape,
  type ToolId,
  type TwoPointTool,
} from "../lib/editor/shapes";
import { render } from "../lib/editor/draw";
import {
  initHistory,
  pushHistory,
  redo as redoHistory,
  undo as undoHistory,
  type EditorState,
  type History,
} from "../lib/editor/history";
import {
  MAX_ZOOM,
  MIN_ZOOM,
  ZOOM_STEP,
  clampPan,
  fitView,
  zoomAroundCursor,
  type View,
} from "../lib/editor/view";
import {
  MIN_CROP,
  clampCropRect,
  cropHit,
  cropImage,
  cropShapes,
  defaultCropRect,
  moveCropRect,
  type CropHandle,
  type CropRect,
} from "../lib/editor/crop";

/** État initial : aucune image, aucune annotation. */
const EMPTY_STATE: EditorState = { image: null, width: 0, height: 0, shapes: [] };

/** Coordonnées pointeur (CSS) → coordonnées NATIVES de l'image (canvas). */
function toNativePoint(canvas: HTMLCanvasElement, clientX: number, clientY: number): Point {
  const rect = canvas.getBoundingClientRect();
  return {
    x: (clientX - rect.left) * (canvas.width / rect.width),
    y: (clientY - rect.top) * (canvas.height / rect.height),
  };
}

/** Point pointeur relatif au CENTRE de la zone (repère du pan et du zoom). */
function toCenterPoint(el: HTMLElement, clientX: number, clientY: number): Point {
  const rect = el.getBoundingClientRect();
  return {
    x: clientX - (rect.left + rect.width / 2),
    y: clientY - (rect.top + rect.height / 2),
  };
}

/** Icônes des outils (traits SVG, sans dépendance). */
const TOOLS: { id: ToolId; label: string; d: string }[] = [
  { id: "arrow", label: "Flèche", d: "M5 19L19 5M11 5h8v8" },
  { id: "rect", label: "Rectangle", d: "M4 5h16v14H4z" },
  { id: "ellipse", label: "Ellipse", d: "M4 12a8 6 0 1 0 16 0 8 6 0 1 0-16 0" },
  { id: "pen", label: "Stylo", d: "M4 20l4-1L20 7l-3-3L5 16l-1 4z" },
  {
    id: "hand",
    label: "Main (déplacer)",
    d: "M18 11V6a2 2 0 0 0-4 0v5M14 10V4a2 2 0 0 0-4 0v2M10 10.5V6a2 2 0 0 0-4 0v8M18 8a2 2 0 1 1 4 0v6a8 8 0 0 1-8 8h-2c-2.8 0-4.5-.86-5.99-2.34l-3.6-3.6a2 2 0 0 1 2.83-2.82L7 15",
  },
];

/** Dessine le cadre de recadrage et ses 8 poignées (coordonnées natives). */
function drawCropOverlay(ctx: CanvasRenderingContext2D, r: CropRect, zoom: number): void {
  const { width: cw, height: ch } = ctx.canvas;
  const lw = Math.max(1, 1.5 / zoom);
  const hs = 9 / zoom;
  ctx.save();
  // Voile semi-opaque hors du cadre (règle pair-impair).
  ctx.fillStyle = "rgba(0,0,0,0.45)";
  ctx.beginPath();
  ctx.rect(0, 0, cw, ch);
  ctx.rect(r.x, r.y, r.w, r.h);
  ctx.fill("evenodd");
  // Cadre.
  ctx.strokeStyle = "rgba(255,255,255,0.95)";
  ctx.lineWidth = lw;
  ctx.strokeRect(r.x, r.y, r.w, r.h);
  // Poignées (grille 3×3 sans le centre).
  const xs = [r.x, r.x + r.w / 2, r.x + r.w];
  const ys = [r.y, r.y + r.h / 2, r.y + r.h];
  ctx.fillStyle = "#ffffff";
  for (const hx of xs) {
    for (const hy of ys) {
      if (hx === xs[1] && hy === ys[1]) continue;
      ctx.fillRect(hx - hs / 2, hy - hs / 2, hs, hs);
    }
  }
  ctx.restore();
}

export default function EditorWindow() {
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const viewportRef = useRef<HTMLDivElement>(null);

  const dragStart = useRef<Point | null>(null); // outils à deux points
  const penDrawing = useRef(false); // stylo : tracé en cours
  const panStart = useRef<{ x: number; y: number; panX: number; panY: number } | null>(null);
  const cropDrag = useRef<{ handle: CropHandle; start: CropRect; x: number; y: number } | null>(
    null,
  );

  const [history, setHistory] = useState<History>(() => initHistory(EMPTY_STATE));
  const [draft, setDraft] = useState<Shape | null>(null);
  const [tool, setTool] = useState<ToolId>("arrow");
  const [color, setColor] = useState<string>(COLORS[0]);
  const [width, setWidth] = useState<number>(WIDTHS[0]);
  const [saved, setSaved] = useState("");
  const [view, setView] = useState<View>({ zoom: 1, panX: 0, panY: 0 });
  const [spaceDown, setSpaceDown] = useState(false);
  const [cropMode, setCropMode] = useState(false);
  const [cropRect, setCropRect] = useState<CropRect | null>(null);

  const { image, width: imgW, height: imgH, shapes } = history.present;
  const canUndo = history.past.length > 0;
  const canRedo = history.future.length > 0;

  // Chargement de l'image à chaque ouverture.
  useEffect(() => {
    const unlisten = listen<string>("editor-opened", (event) => {
      const img = new Image();
      // L'image est servie par le protocole `asset`, à une origine DIFFÉRENTE
      // de la page. Sans `crossOrigin`, le navigateur la traite comme une
      // ressource opaque : le canvas devient « souillé » et `toBlob`
      // (Copier/Enregistrer) lève une SecurityError. Le protocole renvoie
      // `Access-Control-Allow-Origin` = origine de la page, donc une requête
      // CORS anonyme est acceptée et le canvas reste exportable.
      img.crossOrigin = "anonymous";
      img.onload = () => {
        const canvas = canvasRef.current;
        if (canvas) {
          canvas.width = img.naturalWidth;
          canvas.height = img.naturalHeight;
        }
        // La vue repart toujours « Ajuster » à l'ouverture.
        const el = viewportRef.current;
        if (el) {
          setView(fitView(el.clientWidth, el.clientHeight, img.naturalWidth, img.naturalHeight));
        }
        setHistory(
          initHistory({
            image: img,
            width: img.naturalWidth,
            height: img.naturalHeight,
            shapes: [],
          }),
        );
        setDraft(null);
        setSaved("");
        setCropMode(false);
        setCropRect(null);
      };
      img.src = convertFileSrc(event.payload);
    });
    return () => {
      fireAndForget(unlisten.then((off) => off()));
    };
  }, []);

  // Rendu : image + formes validées + forme en cours (+ overlay de recadrage).
  useEffect(() => {
    const canvas = canvasRef.current;
    const ctx = canvas?.getContext("2d");
    if (!canvas || !ctx) return;
    render(ctx, image, draft ? [...shapes, draft] : shapes, canvas.width, canvas.height);
    if (cropMode && cropRect) drawCropOverlay(ctx, cropRect, view.zoom);
  }, [image, shapes, draft, cropMode, cropRect, view.zoom]);

  /** Empile un nouvel état complet (image et/ou annotations) dans l'historique. */
  const pushState = useCallback((next: EditorState) => {
    setHistory((h) => pushHistory(h, next));
  }, []);

  /** Valide une forme posée (nouvel instantané). */
  const commitShape = useCallback((shape: Shape) => {
    setHistory((h) => pushHistory(h, { ...h.present, shapes: [...h.present.shapes, shape] }));
  }, []);

  const undo = useCallback(() => setHistory((h) => undoHistory(h)), []);
  const redo = useCallback(() => setHistory((h) => redoHistory(h)), []);

  const onPointerDown = useCallback(
    (e: ReactPointerEvent<HTMLDivElement>) => {
      const canvas = canvasRef.current;
      if (!image || !canvas) return;
      // 1) Recadrage (prioritaire) : on saisit une poignée ou l'intérieur.
      if (cropMode && cropRect) {
        const p = toNativePoint(canvas, e.clientX, e.clientY);
        const handle = cropHit(cropRect, p, 8 / view.zoom);
        if (!handle) return;
        cropDrag.current = { handle, start: cropRect, x: p.x, y: p.y };
        e.currentTarget.setPointerCapture(e.pointerId);
        return;
      }
      // 2) Déplacement : outil « main » ou barre Espace maintenue.
      if (tool === "hand" || spaceDown) {
        panStart.current = { x: e.clientX, y: e.clientY, panX: view.panX, panY: view.panY };
        e.currentTarget.setPointerCapture(e.pointerId);
        return;
      }
      // 3) Stylo : on démarre une polyligne.
      if (tool === "pen") {
        penDrawing.current = true;
        setDraft(makePolyline(color, width, [toNativePoint(canvas, e.clientX, e.clientY)]));
        e.currentTarget.setPointerCapture(e.pointerId);
        return;
      }
      // 4) Outils à deux points (flèche / rectangle / ellipse).
      const p = toNativePoint(canvas, e.clientX, e.clientY);
      dragStart.current = p;
      setDraft(makeShape(tool as TwoPointTool, color, width, p, p));
      e.currentTarget.setPointerCapture(e.pointerId);
    },
    [image, cropMode, cropRect, view.zoom, view.panX, view.panY, tool, spaceDown, color, width],
  );

  const onPointerMove = useCallback(
    (e: ReactPointerEvent<HTMLDivElement>) => {
      const canvas = canvasRef.current;
      const vp = viewportRef.current;
      if (!canvas || !vp) return;

      // Recadrage en cours.
      if (cropDrag.current) {
        const p = toNativePoint(canvas, e.clientX, e.clientY);
        const d = cropDrag.current;
        setCropRect(moveCropRect(d.start, d.handle, p.x - d.x, p.y - d.y, imgW, imgH));
        return;
      }
      // Déplacement en cours.
      if (panStart.current) {
        const s = panStart.current;
        setView((v) =>
          clampPan(
            { zoom: v.zoom, panX: s.panX + (e.clientX - s.x), panY: s.panY + (e.clientY - s.y) },
            vp.clientWidth,
            vp.clientHeight,
            imgW,
            imgH,
          ),
        );
        return;
      }
      // Stylo en cours : on ajoute des points (seuil dépendant du zoom).
      if (penDrawing.current && draft?.type === "polyline") {
        const p = toNativePoint(canvas, e.clientX, e.clientY);
        const last = draft.points[draft.points.length - 1];
        if (Math.hypot(p.x - last.x, p.y - last.y) >= 1.5 / view.zoom) {
          setDraft({ ...draft, points: [...draft.points, p] });
        }
        return;
      }
      // Outils à deux points en cours.
      if (dragStart.current) {
        const p = toNativePoint(canvas, e.clientX, e.clientY);
        setDraft(makeShape(tool as TwoPointTool, color, width, dragStart.current, p));
      }
    },
    [draft, tool, color, width, view.zoom, imgW, imgH],
  );

  const onPointerUp = useCallback(
    (e: ReactPointerEvent<HTMLDivElement>) => {
      const canvas = canvasRef.current;
      if (!canvas) return;
      if (cropDrag.current) {
        cropDrag.current = null;
        return;
      }
      if (panStart.current) {
        panStart.current = null;
        return;
      }
      if (penDrawing.current) {
        penDrawing.current = false;
        const shape = draft;
        setDraft(null);
        if (shape?.type === "polyline" && !isDegenerate(shape)) commitShape(shape);
        return;
      }
      if (dragStart.current) {
        const p = toNativePoint(canvas, e.clientX, e.clientY);
        const shape = makeShape(tool as TwoPointTool, color, width, dragStart.current, p);
        dragStart.current = null;
        setDraft(null);
        if (!isDegenerate(shape)) commitShape(shape);
      }
    },
    [draft, tool, color, width, commitShape],
  );

  // Zoom molette ancré sous le curseur (écouteur natif NON passif pour pouvoir
  // appeler `preventDefault` et empêcher le scroll de la page).
  useEffect(() => {
    const el = viewportRef.current;
    if (!el) return;
    const onWheel = (e: WheelEvent) => {
      if (!image || cropMode) return;
      e.preventDefault();
      const cursor = toCenterPoint(el, e.clientX, e.clientY);
      const factor = e.deltaY < 0 ? ZOOM_STEP : 1 / ZOOM_STEP;
      setView((v) =>
        zoomAroundCursor(v, v.zoom * factor, cursor, el.clientWidth, el.clientHeight, imgW, imgH),
      );
    };
    el.addEventListener("wheel", onWheel, { passive: false });
    return () => el.removeEventListener("wheel", onWheel);
  }, [image, cropMode, imgW, imgH]);

  const zoomAtCenter = useCallback(
    (factor: number) => {
      const el = viewportRef.current;
      if (!el || !image) return;
      setView((v) =>
        zoomAroundCursor(
          v,
          v.zoom * factor,
          { x: 0, y: 0 },
          el.clientWidth,
          el.clientHeight,
          imgW,
          imgH,
        ),
      );
    },
    [image, imgW, imgH],
  );

  const viewFit = useCallback(() => {
    const el = viewportRef.current;
    if (!el || !image) return;
    setView(fitView(el.clientWidth, el.clientHeight, imgW, imgH));
  }, [image, imgW, imgH]);

  const viewActualSize = useCallback(() => {
    const el = viewportRef.current;
    if (!el || !image) return;
    setView(clampPan({ zoom: 1, panX: 0, panY: 0 }, el.clientWidth, el.clientHeight, imgW, imgH));
  }, [image, imgW, imgH]);

  const enterCrop = useCallback(() => {
    const el = viewportRef.current;
    if (!image || !el) return;
    // Entrer en recadrage remet la vue à « Ajuster » et suspend le dessin.
    setView(fitView(el.clientWidth, el.clientHeight, imgW, imgH));
    setCropRect(defaultCropRect(imgW, imgH));
    setDraft(null);
    setCropMode(true);
  }, [image, imgW, imgH]);

  const cancelCrop = useCallback(() => {
    setCropMode(false);
    setCropRect(null);
  }, []);

  const applyCrop = useCallback(async () => {
    if (!image || !cropRect) return;
    const r = clampCropRect(cropRect, imgW, imgH, MIN_CROP);
    const { source, width: nw, height: nh } = await cropImage(image, r);
    const canvas = canvasRef.current;
    if (canvas) {
      canvas.width = nw;
      canvas.height = nh;
    }
    // Le recadrage est un instantané comme un autre → annulable.
    pushState({ image: source, width: nw, height: nh, shapes: cropShapes(shapes, r) });
    setCropMode(false);
    setCropRect(null);
    setDraft(null);
    const el = viewportRef.current;
    if (el) setView(fitView(el.clientWidth, el.clientHeight, nw, nh));
  }, [image, cropRect, imgW, imgH, shapes, pushState]);

  // Raccourcis clavier : annuler/rétablir, zoom, recadrage, fermeture.
  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      const key = e.key.toLowerCase();
      if (e.code === "Space") {
        setSpaceDown(true);
        // Évite le scroll de la page quand le focus est sur le body.
        if (e.target instanceof HTMLElement && e.target.tagName === "BODY") e.preventDefault();
        return;
      }
      if (e.ctrlKey && key === "z" && !e.shiftKey) {
        e.preventDefault();
        undo();
      } else if (e.ctrlKey && (key === "y" || (key === "z" && e.shiftKey))) {
        e.preventDefault();
        redo();
      } else if (e.ctrlKey && key === "0") {
        e.preventDefault();
        viewFit();
      } else if (e.ctrlKey && key === "1") {
        e.preventDefault();
        viewActualSize();
      } else if (e.key === "Enter" && cropMode) {
        e.preventDefault();
        fireAndForget(applyCrop());
      } else if (e.key === "Escape") {
        if (cropMode) cancelCrop();
        else fireAndForget(hideEditor());
      }
    };
    const onKeyUp = (e: KeyboardEvent) => {
      if (e.code === "Space") setSpaceDown(false);
    };
    window.addEventListener("keydown", onKeyDown);
    window.addEventListener("keyup", onKeyUp);
    return () => {
      window.removeEventListener("keydown", onKeyDown);
      window.removeEventListener("keyup", onKeyUp);
    };
  }, [undo, redo, viewFit, viewActualSize, cropMode, cancelCrop, applyCrop]);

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

  const cursor = tool === "hand" || spaceDown ? "grab" : "crosshair";
  const zoomPct = Math.round(view.zoom * 100);

  return (
    <div className="flex h-screen flex-col bg-canvas text-ink">
      {/* Barre d'outils : dessin / action */}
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

        {cropMode ? (
          <>
            <button
              type="button"
              onClick={() => fireAndForget(applyCrop())}
              title="Appliquer le recadrage (Entrée)"
              className="rounded-[10px] bg-accent px-3 py-1.5 text-[12px] font-semibold text-canvas transition hover:brightness-110"
            >
              Appliquer
            </button>
            <button
              type="button"
              onClick={cancelCrop}
              title="Annuler le recadrage (Échap)"
              className="rounded-[10px] border border-line bg-white/5 px-3 py-1.5 text-[12px] font-semibold text-ink transition hover:bg-white/10"
            >
              Annuler
            </button>
          </>
        ) : (
          <button
            type="button"
            onClick={enterCrop}
            disabled={!image}
            title="Recadrer"
            aria-label="Recadrer"
            className="flex h-8 items-center gap-1.5 rounded-lg border border-line bg-white/5 px-2.5 text-[12px] font-semibold text-muted transition hover:bg-white/10 disabled:opacity-40"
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
              <path d="M6 2v14a2 2 0 0 0 2 2h14M18 22V8a2 2 0 0 0-2-2H2" />
            </svg>
            Recadrer
          </button>
        )}

        <span className="mx-1 h-6 w-px bg-line" />

        <button
          type="button"
          onClick={undo}
          disabled={!canUndo}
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
          disabled={!canRedo}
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

      {/* Zone de travail : le canvas est dimensionné en CSS (zoom) mais son
          bitmap reste en résolution native. */}
      <div
        ref={viewportRef}
        onPointerDown={onPointerDown}
        onPointerMove={onPointerMove}
        onPointerUp={onPointerUp}
        className="relative flex flex-1 items-center justify-center overflow-hidden bg-canvas [background-image:repeating-conic-gradient(#0f1218_0%_25%,#131722_0%_50%)] [background-size:22px_22px]"
        style={{ cursor, touchAction: "none" }}
      >
        <canvas
          ref={canvasRef}
          className={`block rounded-md border border-line shadow-2xl ${image ? "" : "hidden"}`}
          style={{
            width: imgW * view.zoom,
            height: imgH * view.zoom,
            transform: `translate(${view.panX}px, ${view.panY}px)`,
          }}
        />
        {!image && <span className="text-muted">Chargement…</span>}
      </div>

      {/* Pied de page : dimensions + zoom + actions */}
      <div className="flex items-center justify-between border-t border-line bg-surface px-3 py-2 text-[11px] text-muted">
        <div className="flex items-center gap-2">
          <span>{imgW > 0 ? `${imgW} × ${imgH}` : "Aucune image"}</span>
          <span className="mx-1 h-4 w-px bg-line" />
          <button
            type="button"
            onClick={() => zoomAtCenter(1 / ZOOM_STEP)}
            disabled={!image || view.zoom <= MIN_ZOOM}
            title="Zoom arrière"
            aria-label="Zoom arrière"
            className="flex h-6 w-6 items-center justify-center rounded-md border border-line bg-white/5 transition hover:bg-white/10 disabled:opacity-40"
          >
            −
          </button>
          <button
            type="button"
            onClick={viewActualSize}
            disabled={!image}
            title="Taille réelle (Ctrl+1)"
            className="min-w-[52px] rounded-md border border-line bg-white/5 px-2 py-1 tabular-nums transition hover:bg-white/10 disabled:opacity-40"
          >
            {zoomPct} %
          </button>
          <button
            type="button"
            onClick={() => zoomAtCenter(ZOOM_STEP)}
            disabled={!image || view.zoom >= MAX_ZOOM}
            title="Zoom avant"
            aria-label="Zoom avant"
            className="flex h-6 w-6 items-center justify-center rounded-md border border-line bg-white/5 transition hover:bg-white/10 disabled:opacity-40"
          >
            +
          </button>
          <button
            type="button"
            onClick={viewFit}
            disabled={!image}
            title="Ajuster (Ctrl+0)"
            className="rounded-md border border-line bg-white/5 px-2 py-1 font-semibold transition hover:bg-white/10 disabled:opacity-40"
          >
            Ajuster
          </button>
        </div>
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

- [ ] **Step 2 : Vérifier la compilation**

Run: `npx tsc --noEmit`
Expected: **PASS (0 erreur)**. C'est la première fois que tout le projet recompile depuis Task 2.

> Si `tsc` signale `noUnusedLocals`, vérifier qu'aucun import de l'encadré initial n'a été oublié (l'import `clampZoom` ne doit **pas** être présent : `zoomAroundCursor` l'applique déjà).

- [ ] **Step 3 : Commit**

```bash
git add src/windows/EditorWindow.tsx
git commit -m "feat(sp2b): integration editeur (historique, stylo, zoom/pan, recadrage, UI)"
```

---

## Task 7 : Vérification finale (manuelle) et préparation de la PR

**Files:** aucun (vérification).

- [ ] **Step 1 : Garde-fou automatisé (WSL)**

Run: `npx tsc --noEmit`
Expected: PASS (0 erreur).

- [ ] **Step 2 : Contrôle fonctionnel (PowerShell Windows)**

Run (depuis PowerShell) : `npm run tauri dev`
Puis vérifier, dans l'ordre :

1. **Stylo** : sélectionner « Stylo », tracer une courbe → tracé lissé ; un simple clic ne crée **pas** de forme.
2. **Zoom molette** : molette au-dessus d'un détail → le point sous le curseur reste immobile ; bornes 10 %–800 % (boutons `−`/`+` désactivés aux extrémités).
3. **Zoom/pan** : `Ctrl+0` → Ajuster ; `Ctrl+1` → 100 % ; outil « Main » glisser, puis `Espace`+glisser → déplacement borné (on atteint les bords, pas de vide au-delà).
4. **Recadrage** : « Recadrer » → voile + cadre + 8 poignées ; redimensionner par une poignée, déplacer par l'intérieur ; `Entrée` (ou « Appliquer ») → image recadrée, **annotations conservées et décalées** ; `Ctrl+Z` → **recadrage annulé** (image + annotations restaurées).
5. **Recadrage annulé** : « Recadrer » puis `Échap` → retour à l'état initial sans modification.
6. **Échap hors recadrage** → ferme la fenêtre.
7. **Export** : « Copier » et « Enregistrer » → l'image exportée est **nette** (résolution native), sans le voile de recadrage ni la mise à l'échelle écran.

- [ ] **Step 3 : Créer la branche d'implémentation et pousser**

```bash
git switch main
git pull
git switch -c feat/sp2b-editor
git push -u origin feat/sp2b-editor
```

> La branche part de `main` (**après** fusion de la PR docs #23). Les commits des Tasks 1 à 6 peuvent être rejoués ici, ou la branche docs peut être utilisée directement si elle a été fusionnée puis ré-embranchée.

- [ ] **Step 4 : Ouvrir la PR vers `main`**

Utiliser le corps suivant :

```markdown
## SP2b — Éditeur v2 : Stylo, Recadrage, Zoom

Implémente `docs/superpowers/specs/2026-12-02-screencapt-sp2b-editor-design.md`.

### Ajouts
- **Stylo libre** : polyligne lissée (courbes quadratiques), couleur/épaisseur partagées.
- **Recadrage** : mode dédié à 8 poignées (Appliquer/Annuler), annulable via l'historique, annotations décalées et conservées.
- **Zoom/déplacement** : molette ancrée sous le curseur (10–800 %), outil « Main » + `Espace`, contrôles dans le pied de page (`Ctrl+0` Ajuster, `Ctrl+1` 100 %).

### Nature
- **Front uniquement** : aucun changement Rust.
- Modules purs ajoutés : `history.ts`, `view.ts`, `crop.ts` ; extensions `shapes.ts`, `draw.ts`.

### Vérification
- `npx tsc --noEmit` : 0 erreur.
- Contrôles manuels (7 points) : OK dans `npm run tauri dev`.

Closes: suivi SP2b.
```

```bash
gh pr create --base main --head feat/sp2b-editor \
  --title "SP2b — Éditeur v2 (Stylo, Recadrage, Zoom)" \
  --body-file /tmp/sp2b-impl-pr.md
```

---

## Récapitulatif & ordre d'exécution

| # | Tâche | Fichier(s) | État attendu après |
|---|-------|-----------|--------------------|
| 1 | Historique par instantanés | `history.ts` (créer) | `tsc` OK (module isolé) |
| 2 | Polyligne + outils + géométrie | `shapes.ts` | `tsc` : **erreur attendue** dans `EditorWindow.tsx` |
| 3 | Rendu du stylo | `draw.ts` | idem Task 2 |
| 4 | Zoom/pan purs | `view.ts` (créer) | idem Task 2 |
| 5 | Géométrie recadrage + `cropImage` | `crop.ts` (créer) | idem Task 2 |
| 6 | Réintégration | `EditorWindow.tsx` | **`tsc` PASS** |
| 7 | Vérification + PR | — | PR ouverte |

> **Important :** Tasks 2 → 5 peuvent être menées dans une même session ; le projet ne recompile complètement qu'après la Task 6. Si tu préfères un état toujours vert, exécute les Tasks 2–6 d'affilée sans t'arrêter sur l'erreur connue de `EditorWindow.tsx`.
