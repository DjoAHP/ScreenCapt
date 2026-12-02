# ScreenCapt — SP2b · Éditeur d'annotation (v2 : Stylo, Recadrage, Zoom) — Spécification

> Statut : **conception validée** (à implémenter après plan détaillé et accord).
> Dépend de : SP2a (éditeur v1, fusionné dans `main`).
> Dernière mise à jour : 2026-12-02.

---

## 1. Objectif

Étendre l'éditeur d'annotation livré en SP2a avec trois ajouts :

- **Stylo libre** — dessiner à main levée (tracé lissé), même couleur/épaisseur que les autres formes.
- **Recadrage** — découper la capture pour ne garder que la zone utile.
- **Zoom** — agrandir/réduire la vue pour annoter précisément les petits détails.

SP2b **ne change pas le backend Rust** : tout se joue côté front (React/TS). Le
recadrage produit une nouvelle image **dans le client** ; l'export réutilise les
ponts existants `copy_edited_image` / `save_edited_image`.

---

## 2. Décisions cadrées (accord utilisateur)

| Sujet | Décision |
|---|---|
| **Périmètre** | **Une seule** spec + un seul plan pour les trois ajouts. |
| **Historique** | Instantanés **`{ image, width, height, shapes }`** → le recadrage devient annulable via le **même** mécanisme que les formes. |
| **Recadrage** | **Mode dédié avec cadre à poignées** (style Photoshop/Lightroom) : cadre préposé, 8 poignées, extérieur assombri, barre **Appliquer / Annuler**. |
| **Recadrage ↔ annotations** | Les annotations **sont conservées** (décalées avec l'image) ; le recadrage est **annulable**. |
| **Stylo** | Tracé **lissé** (courbes), épaisseur constante, extrémités arrondies, réutilise couleur + épaisseur ; stocké comme **forme vectorielle**. Pas de pression (souris). |
| **Zoom** | **Molette ancrée sous le curseur** + **outil « main »** (et bouton du milieu / `Espace`+glisser) ; contrôles dans le **pied de page** ; `Ctrl+0` = Ajuster, `Ctrl+1` = 100 %. Vue repart **Ajuster** à chaque ouverture. Zoom **jamais** inclus dans l'export. |
| **Disposition UI** | **Layout A** : barre d'outils pour le dessin/l'action, navigation (zoom) dans le pied de page. |

---

## 3. Vue d'ensemble de l'architecture

L'éditeur reste un **`<canvas>` unique** + un **modèle vectoriel** de formes. On
ajoute trois modules **purs** (sans DOM, donc lisibles et testables mentalement)
et on généralise l'état pour intégrer l'image à l'historique.

```
src/lib/editor/
├── shapes.ts   (modif)  types des formes + géométrie pure (translate)
├── draw.ts     (modif)  rendu canvas (ajout du stylo)
├── history.ts  (neuf)   EditorState + undo/redo purs (borné)
├── view.ts     (neuf)   zoom/pan purs (bornes, ajuster, ancrage curseur)
└── crop.ts     (neuf)   géométrie du recadrage + production de la nouvelle image

src/windows/EditorWindow.tsx  (modif)  orchestration : outils, mode recadrage, zoom, historique
```

**Principe clé (zoom purement présentatif).** Les formes sont stockées en
**coordonnées natives** de l'image. Le zoom ne fait que changer la **taille CSS**
du canvas (`width = imgW × zoom`, `height = imgH × zoom`). Le mapping pointeur
existant `canvas.width / rect.width` **absorbe l'échelle automatiquement** :
`render`, le dessin et la conversion de coordonnées sont **inchangés**.

---

## 4. Modèle de données & historique

### 4.1 Formes (`src/lib/editor/shapes.ts`)

```ts
/** Outils de dessin + navigation. */
export type ToolId = "arrow" | "rect" | "ellipse" | "pen" | "hand";

interface Base {
  color: string;   // ex. "#22C3E6"
  width: number;   // épaisseur du trait (2 | 4 | 6)
}

export interface ArrowShape    extends Base { type: "arrow";    x1: number; y1: number; x2: number; y2: number }
export interface RectShape     extends Base { type: "rect";     x: number; y: number; w: number; h: number }
export interface EllipseShape  extends Base { type: "ellipse";  x: number; y: number; w: number; h: number }
/** Tracé main levée : suite de points, lissée au rendu. */
export interface PolylineShape extends Base { type: "polyline"; points: Point[] }

export type Shape = ArrowShape | RectShape | EllipseShape | PolylineShape;
```

- `makeShape` reste pour flèche/rect/ellipse. Le stylo est construit
  directement : `{ type: "polyline", color, width, points }`.
- **Géométrie pure ajoutée** :
  - `translateShape(s, dx, dy): Shape` — décale une forme (tous types).
  - `translateShapes(shapes, dx, dy): Shape[]` — décale une liste.
- `isDegenerate` couvre la polyligne : boîte englobante `< 3 px` **ou** longueur
  du tracé `< 4 px` → ignorée (clic parasite).

### 4.2 État & historique (`src/lib/editor/history.ts`)

```ts
/** Instantané complet de l'éditeur (image + annotations). */
export interface EditorState {
  image: CanvasImageSource | null;  // HTMLImageElement ou ImageBitmap
  width: number;                     // largeur native
  height: number;                    // hauteur native
  shapes: Shape[];
}

export interface History {
  present: EditorState;
  past: EditorState[];
  future: EditorState[];
}

export const UNDO_LIMIT = 50;

export function initHistory(state: EditorState): History;
export function pushHistory(h: History, next: EditorState): History;  // past.push(present), future=[], present=next
export function undo(h: History): History;                            // present→future, past.pop→present
export function redo(h: History): History;                            // present→past, future.pop→present
```

- On remplace les trois états `shapes` / `past: Shape[][]` / `future: Shape[][]`
  de SP2a par **un seul** `useState<History>`.
- `image` est une **référence** (jamais mutée) : les instantanés la partagent, seul
  un recadrage en crée une nouvelle. Coût mémoire négligeable.
- **Pose d'une forme** = `pushHistory(history, { ...present, shapes: [...present.shapes, forme] })`.
- **Recadrage** = `pushHistory(history, { image: nouvelleImage, width, height, shapes: cropShapes(...) })`
  → **annulable comme une forme**, aucun cas particulier.

### 4.3 Rendu (`src/lib/editor/draw.ts`)

Le rendu global (`render`) ne change pas. On ajoute le cas **polyligne** dans
`drawShape` :

- Relier les points par des **courbes quadratiques** passant par les **milieux de
  segments** (lissage) : `moveTo(p0)` puis, pour chaque point intermédiaire
  `pi`, `quadraticCurveTo(pi, milieu(pi, pi+1))`, puis `lineTo`/`quadraticCurveTo`
  vers le dernier point.
- `lineJoin = lineCap = "round"`, `lineWidth = width`, `strokeStyle = color`.
- Cas dégénérés : 1 point → point plein de rayon `width` ; 2 points → segment.
- **Optimisation du tracé** : lors de l'accumulation, on ignore tout point à
  moins de **~1,5 px natif** du dernier point retenu (limite le nombre de points).

---

## 5. Zoom & déplacement (`src/lib/editor/view.ts`)

```ts
export const MIN_ZOOM = 0.1;   // 10 %
export const MAX_ZOOM = 8;     // 800 %
export const ZOOM_STEP = 1.1;  // facteur par cran de molette

export interface View { zoom: number; panX: number; panY: number }

export function clampZoom(zoom: number): number;
export function fitView(vw: number, vh: number, iw: number, ih: number, padding: number): View; // zoom = min(1, (vw-2p)/iw, (vh-2p)/ih), pan = 0
export function zoomAroundCursor(v: View, nextZoom: number, cursor: Point, vw: number, vh: number): View;
export function clampPan(v: View, vw: number, vh: number, iw: number, ih: number, margin: number): View;
```

### 5.1 Structure DOM de la vue

```html
<!-- viewport : zone visible, rognée -->
<div ref={viewportRef} class="relative flex-1 overflow-hidden">
  <!-- wrapper centré, translaté par le pan -->
  <div style="position:absolute; left:50%; top:50%;
              transform: translate(-50%,-50%) translate(panXpx, panYpx)">
    <!-- canvas natif, taille CSS = natif × zoom -->
    <canvas style="width: {imgW*zoom}px; height: {imgH*zoom}px" />
    <!-- en mode recadrage : cadre + poignées + extérieur assombri -->
    {cropping && <div class="absolute inset-0"><!-- overlay recadrage --></div>}
  </div>
</div>
```

- Le canvas garde sa résolution **native** (`canvas.width = imgW`) ; seule sa
  **taille CSS** suit le zoom (le navigateur étire le bitmap — flou d'affichage
  acceptable ; l'export reste net car les formes sont en coordonnées natives).
- Le **pan** est une translation du wrapper. La fonction `toNativePoint` de SP2a
  est **réutilisée telle quelle** (`getBoundingClientRect` reflète taille + pan).

### 5.2 Interactions

| Action | Effet |
|---|---|
| **Molette** | `zoom = clampZoom(zoom × ZOOM_STEP^(±1))`, recalé pour garder le point **natif sous le curseur** immobile (`zoomAroundCursor`). |
| **Outil « main »** | Curseur `grab`; glisser = `pan += delta` (borné par `clampPan`). |
| **Bouton du milieu** ou **`Espace` + glisser** | Même déplacement, quel que soit l'outil de dessin actif. |
| **`Ctrl+0`** | « Ajuster » (`fitView`, pan remis à 0). |
| **`Ctrl+1`** | 100 % (`zoom = 1`, pan conservé puis borné). |

- **Mode « Ajuster »** : tant que l'utilisateur n'a pas zoomé/déplacé manuellement,
  un **redimensionnement de fenêtre** recalcule `fitView` (suivi via
  `ResizeObserver`). Un zoom/pan manuel désactive ce suivi ; « Ajuster » le réactive.
- Bornes : `zoom ∈ [0.1, 8]` ; `clampPan` empêche l'image de sortir entièrement
  de la zone (marge ~40 px).
- **Reset à chaque ouverture** : l'ouverture réinitialise l'historique **et** la
  vue à « Ajuster ».

---

## 6. Stylo libre

- **Outil** `pen` : `onPointerDown` démarre un tableau `points = [p]`.
- `onPointerMove` : si `dist(p, dernier) ≥ 1,5 px natif`, on ajoute le point et on
  met à jour la **forme en cours** (`draft`) = `PolylineShape`.
- `onPointerUp` : si non dégénérée → **`pushHistory`** (pose classique).
- Le `draft` est rendu **par-dessus** les formes validées (comme en SP2a), puis
  « poussé » dans l'historique au relâchement.
- Rendu : cf. §4.3 (courbes lissées).
- Pas de largeur variable (pression souris indisponible) : épaisseur constante.

---

## 7. Recadrage

### 7.1 Entrée / sortie du mode

- Bouton **« Recadrer »** (barre d'outils) → `cropping = true`.
  - Le **dessin est suspendu** (pointeur = réticule/`crosshair`).
  - Le **zoom/pan restent actifs** (mapping natif correct), mais la vue est
    d'abord remise en **Ajuster** pour partir d'un cadrage lisible.
  - Cadre initial : **toute l'image** `{ x:0, y:0, w:imgW, h:imgH }`.
- **`Entrée`** = Appliquer ; **`Échap`** = Annuler (revient à l'outil précédent,
  **sans fermer la fenêtre**). `Échap` hors recadrage ferme la fenêtre (SP2a).

### 7.2 Manipulation du cadre

- Cadre stocké en **coordonnées natives** ; affiché à l'échelle (× zoom).
- **8 poignées** (4 coins + 4 milieux d'arêtes) + **corps** déplaçable.
- **Extérieur assombri** (`box-shadow` large ou 4 rectangles).
- Le test de collision des poignées se fait en **coordonnées d'affichage**
  (tolérance ~9 px CSS) pour rester précis à tout zoom.
- **Garde-fous** : cadre **borné à l'image** ; taille minimale **`min = 16 px`**
  natif (appliquée par `clampCropRect`, donc le cadre ne peut jamais devenir
  dégénéré).

### 7.3 Application

```ts
// src/lib/editor/crop.ts
export interface CropRect { x: number; y: number; w: number; h: number }

export function defaultCropRect(iw: number, ih: number): CropRect;          // image entière
export function clampCropRect(r: CropRect, iw: number, ih: number, min: number): CropRect;
export function cropShapes(shapes: Shape[], r: CropRect): Shape[];           // translate(-x,-y) + retire les formes hors cadre

export async function cropImage(
  image: CanvasImageSource, r: CropRect,
): Promise<{ source: CanvasImageSource; width: number; height: number }>;
```

- `cropImage` : `createImageBitmap(image, round(x), round(y), round(w), round(h))`
  (découpe **directement**, une ligne). **Repli** si indisponible : nouveau
  `<canvas>` + `drawImage(source, x, y, w, h, 0, 0, w, h)`.
- `cropShapes` : `translateShapes(shapes, -x, -y)` puis retire toute forme dont la
  **boîte englobante** n'intersecte pas `[0,w]×[0,h]`. Les formes **partielles**
  (à cheval sur le bord) sont **conservées** — le canvas les rogne naturellement.
- Puis : `pushHistory(history, { image, width, height, shapes: cropShapes(...) })`,
  `cropping = false`, vue remise en **Ajuster**.

---

## 8. Interface (layout A)

### 8.1 Barre d'outils

`[Flèche] [Rectangle] [Ellipse] [Stylo] [Main]  ·  [couleurs ×5]  ·  [2] [4] [6]  ·  [Recadrer]  ·  [Annuler] [Rétablir]`

- Les boutons d'outils actifs passent en accent (comportement SP2a).
- **Main** = outil de navigation (curseur `grab`/`grabbing`).
- **Recadrer** = action (texte), pas un outil permanent.

### 8.2 Zone image

- Pointeur selon le mode : `crosshair` (dessin), `grab`/`grabbing` (main),
  `crosshair` + poignées `nwse-resize`/`nesw-resize`/`ns-resize`/`ew-resize`
  (recadrage).
- Rendu du canvas : inchangé (image + formes + `draft`).

### 8.3 Pied de page

- **Gauche** : indicateur de zoom `−  [100 %]  +  Ajuster` (contrôles cliquables ;
  le pourcentage est le `zoom` arrondi).
- **Droite** : `largeur × hauteur` · message (`Copié ✓` / `Enregistré ✓`) ·
  **Fermer** · **Copier** · **Enregistrer** (SP2a inchangé).

### 8.4 Raccourcis

| Touche | Effet |
|---|---|
| `Ctrl+Z` / `Ctrl+Y` (`Ctrl+Shift+Z`) | Annuler / Rétablir (SP2a) |
| `Ctrl+0` | Ajuster |
| `Ctrl+1` | 100 % |
| `Entrée` (mode recadrage) | Appliquer le recadrage |
| `Échap` | Annuler le recadrage ; sinon fermer la fenêtre |

---

## 9. Fichiers touchés

| Fichier | Nature | Rôle |
|---|---|---|
| `src/lib/editor/shapes.ts` | modif | `PolylineShape`, `ToolId` étendu, `translateShape(s)` |
| `src/lib/editor/draw.ts` | modif | rendu du stylo (courbes lissées) |
| `src/lib/editor/history.ts` | **nouveau** | `EditorState`, `History`, undo/redo purs |
| `src/lib/editor/view.ts` | **nouveau** | zoom/pan purs (`fitView`, `zoomAroundCursor`, `clampPan`, …) |
| `src/lib/editor/crop.ts` | **nouveau** | géométrie du recadrage + `cropImage` |
| `src/windows/EditorWindow.tsx` | modif | `EditorState`/historique, outils Stylo/Main, mode recadrage, zoom/pan, UI |

**Inchangés** : tout `src-tauri/**`, `src/lib/tauri.ts`, `src/main.tsx`,
`src/windows/PreviewWindow.tsx`. Aucune nouvelle dépendance.

---

## 10. Périmètre

**Inclus (SP2b)**
- Stylo libre (polyligne lissée, annulable).
- Recadrage (mode à poignées, préservation des annotations, annulable).
- Zoom (molette + main + contrôles pied de page).
- Historique généralisé `{ image, width, height, shapes }`.

**Hors périmètre (SP2b)**
- Stylo à pression/largeur variable.
- Sélection / déplacement / redimensionnement d'une forme **après** sa pose.
- Remplissage des rectangles/ellipses, épaisseur en `px` libre, pipette.
- Rotation, symétrie, tampon, texte (retiré en SP2a), OCR, capture défilante.
- Zoom « net » (re-rendu à l'échelle) : le zoom est **affiché** étiré ; l'export
  reste net car les formes sont en coordonnées natives.

---

## 11. Tests & vérification

**Front**
- `npx tsc --noEmit` → **0 erreur** (seule vérif automatisée ; pas de runner front
  dans le projet, YAGNI — identique à SP2a).
- Les modules `history.ts`, `view.ts`, `crop.ts` sont **purs** et pourront être
  couverts si un runner est ajouté un jour ; on ne l'ajoute **pas** ici.

**Contrôle manuel (Windows, `npm run tauri dev`)**
1. Capture écran → **Annoter** → l'éditeur s'ouvre (image ajustée).
2. **Stylo** : tracer plusieurs traits ; vérifier le lissage ; `Ctrl+Z`/`Ctrl+Y`.
3. **Zoom** : molette (le point sous le curseur reste fixe), outil Main,
   `Ctrl+0` / `Ctrl+1`, redimensionnement de fenêtre en mode « Ajuster ».
4. **Recadrage** : entrer dans le mode, ajuster les poignées, `Appliquer` →
   l'image est réduite, **les annotations survivent** (décalées) ; `Ctrl+Z`
   restaure l'image **et** les annotations.
5. `Échap` en mode recadrage → annule sans fermer ; `Échap` sinon → ferme.
6. **Copier / Enregistrer** → la sortie est à la **résolution native**
   (indépendante du zoom) et contient stylo + recadrage.
7. Fermer → réouvrir une capture → tout repart à zéro (image, formes, vue ajustée).

---

## 12. Risques & mitigations

| Risque | Mitigation |
|---|---|
| **Perf** du tracé main levée (re-rendu complet à chaque `pointermove`) | Points espacés (≥ 1,5 px), `draft` redessiné seul ; si besoin, throttler via `requestAnimationFrame` ou dessiner le `draft` sur un canvas superposé. |
| `createImageBitmap` indisponible / comportement | Repli `<canvas>` + `drawImage` (documenté §7.3). |
| Zoom fluide et ancrage « sautillant » | Ancrage recalculé après `clampPan`/`clampZoom` ; bornes larges. |
| Poignées imprécises à fort zoom | Test de collision en **coordonnées d'affichage** (tolérance CSS constante). |
| Formes à cheval sur le bord après recadrage | Conservées ; le canvas rogne au rendu (comportement attendu). |
| Flou d'affichage à fort zoom | Assumé : vue étirée ; export **net** (formes vectorielles natives). |
| Régression SP2a (mapping pointeur) | `toNativePoint` **inchangé** ; zoom purement présentatif. |

---

## 13. Note d'architecture

La généralisation de l'état en `{ image, shapes }` est le **seul** changement
structurant : elle unifie formes et recadrage sous un historique d'instantanés
déjà éprouvé, sans introduire de « journal de commandes ». Les modules ajoutés
(`history`, `view`, `crop`) sont **purs** et sans dépendance, ce qui garde
`EditorWindow.tsx` comme unique point d'orchestration — cohérent avec le parti
pris SP2a (pas de Konva/Fabric, pas de framework d'état).
