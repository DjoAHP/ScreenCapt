# ScreenCapt — SP2a · Éditeur d'annotation (v1) — Spécification

> Statut : **conception validée** (à implémenter après plan détaillé et accord).
> Dépend de : jalons D (aperçu), E1 (enregistrement), B1 (réglages).
> Dernière mise à jour : 2026-12-02.

> **Écarts constatés en test (2026-12-02).** L'implémentation livrée diffère de la
> conception sur trois points, ajustés/corrigés en cours de route :
> 1. **Outil Texte retiré** (non fonctionnel et sans besoin réel) : la v1 se
>    limite à Flèche, Rectangle et Ellipse.
> 2. **Canvas « souillé »** — l'image servie par le protocole `asset` (origine
>    distincte de la page) rendait `toBlob` impossible (`SecurityError`) ;
>    corrigé par `img.crossOrigin = "anonymous"`.
> 3. **Fenêtre `editor`** — ajoutée aux capabilities (sinon l'IPC `listen` est
>    refusé) et **cachée** à la fermeture au lieu d'être détruite (sinon elle
>    n'était plus rouvrable).

---

## 1. Objectif

Livrer la **première version de l'éditeur d'annotation** (SP2a) : immédiatement
après une capture, l'utilisateur peut **annoter** l'image (flèche, rectangle,
ellipse, texte), choisir **couleur** et **épaisseur**, **annuler/rétablir**, puis
**copier** dans le presse-papier ou **enregistrer** sur le disque.

SP2 est découpé en deux :

- **SP2a (cette spec)** : fenêtre éditeur + 4 outils + couleur/épaisseur +
  Annuler/Rétablir + Copier/Enregistrer.
- **SP2b (spec ultérieure)** : **Stylo libre**, **Recadrage**, **zoom**.

---

## 2. Décisions cadrées (accord utilisateur)

| Sujet | Décision |
|---|---|
| Fenêtre | **Nouvelle fenêtre Tauri `editor`**, préchargée cachée, sur le pattern multi-fenêtres existant. |
| Habillage | **Barre de titre Windows native** + `theme: "Dark"`. Zéro barre custom (simplicité). |
| Rendu | **`<canvas>` unique** + **modèle vectoriel** des annotations (`shapes[]`). |
| Annuler/Rétablir | Piles de **snapshots** du tableau `shapes` (pas de commandes inverses). |
| Pont front → Rust | **Octets PNG en binaire** via l'IPC Tauri (`Uint8Array` + `InvokeBody::Raw`). Aucune dépendance `base64`. |
| Presse-papier | Réutilise **`clipboard::copy_image`** (CF_DIB). |
| Enregistrement | Réutilise **`storage::encode`** et le **format des réglages** (PNG/JPEG/WebP). |
| Coordonnées | Les formes sont stockées en **coordonnées natives de l'image** ; l'affichage seul est mis à l'échelle. |

---

## 3. Fenêtre éditeur

### 3.1 Déclaration (`src-tauri/tauri.conf.json`)

Nouvelle entrée, calquée sur le pattern `preview`/`overlay` :

```jsonc
{
  "label": "editor",
  "title": "Éditeur",
  "width": 1000,
  "height": 700,
  "minWidth": 720,
  "minHeight": 520,
  "resizable": true,
  "decorations": true,      // barre de titre Windows native
  "theme": "Dark",
  "visible": false,          // préchargée cachée, comme les autres
  "focus": false,
  "center": true
}
```

> Pas de `transparent`, pas d'`alwaysOnTop` : c'est une fenêtre normale.
> L'image est **mise à l'échelle en CSS** (« contain ») dans la zone canvas ;
> la fenêtre garde une taille fixe par défaut (redimensionnable).

### 3.2 Portée de l'asset protocol

Le scope `assetProtocol` couvre déjà `$TEMP/**` et `$PICTURE/**`, ce qui suffit
pour **charger** l'image source (`convertFileSrc`) depuis la fenêtre éditeur.
**Aucun changement** de scope requis.

### 3.3 Cycle de vie

```
Aperçu → bouton « Annoter »
  → invoke('open_editor', { path })
      → Rust : masque la fenêtre `preview`
      → Rust : émet EDITOR_OPENED { path } vers la fenêtre `editor`
      → Rust : editor.show() + editor.set_focus()
  → Front (listener déjà branché) : dessine l'image sur le canvas
  → « Annuler »/« Fermer » → invoke('hide_editor') → editor.hide()
```

L'événement est émis **avant** `show()` (pattern maison : le listener est
branché dès le lancement de l'app, cf. `OverlayWindow`), pour ne jamais afficher
un canvas vide.

---

## 4. Modèle vectoriel (`src/lib/editor/shapes.ts`)

```ts
export type ToolId = "arrow" | "rect" | "ellipse" | "text";

interface Base {
  color: string;   // ex. "#22C3E6"
  width: number;   // épaisseur du trait (2 | 4 | 6)
}

export interface ArrowShape   extends Base { type: "arrow";   x1: number; y1: number; x2: number; y2: number }
export interface RectShape    extends Base { type: "rect";    x: number; y: number; w: number; h: number }
export interface EllipseShape extends Base { type: "ellipse"; x: number; y: number; w: number; h: number }
export interface TextShape    extends Base { type: "text";    x: number; y: number; text: string; size: number }

export type Shape = ArrowShape | RectShape | EllipseShape | TextShape;

/** État complet de l'éditeur (sérialisable → snapshots undo/redo). */
export interface EditorState {
  shapes: Shape[];
}
```

- **Géométrie pure** : les helpers `normalizeRect` (gère les glissers
  « à l'envers »), `rectFromDrag`, `isPointInRect`, etc. vivent ici → testables
  mentalement, sans DOM.
- **`shapes` est immuable** : toute mutation crée un nouveau tableau (nécessaire
  pour des snapshots sûrs).

### 4.1 Rendu (`src/lib/editor/draw.ts`)

```ts
/** Redessine tout : image de fond puis formes (le rendu est idempotent). */
export function render(
  ctx: CanvasRenderingContext2D,
  image: CanvasImageSource | null,
  shapes: Shape[],
  imageW: number,
  imageH: number,
): void;
```

- Le canvas a une taille **native** (`canvas.width = imageW`) ; son affichage est
  mis à l'échelle par CSS (`max-width/max-height`, `object-fit: contain`
  équivalent pour un canvas → largeur/hauteur CSS calculées).
- **Mapping pointeur** : `scale = imageW / canvas.getBoundingClientRect().width`
  → `x = (e.clientX - rect.left) * scale`. Inversement pour l'affichage, géré par
  le navigateur (aucune transformation manuelle).
- `render` est appelé à chaque changement (pose, suppression, undo, resize).
  C'est ce qui rend l'export **trivial** : on lit directement le canvas.

---

## 5. Outils SP2a

| Outil | Interaction | Forme produite |
|---|---|---|
| **Flèche** | glisser du point A au point B | trait + pointe (repère `arrow`) |
| **Rectangle** | glisser (coins opposés) | contour `rect` |
| **Ellipse** | glisser (boîte englobante) | contour `ellipse` |
| **Texte** | clic → champ inline → `Entrée` valide / `Échap` annule | `text` |

- **Barre d'outils** : outils · séparateur · **5 couleurs** (`#22C3E6` défaut,
  `#F87171`, `#FBBF24`, `#E7EAF3`, `#34D399`) · séparateur · **épaisseur** (2/4/6)
  · séparateur · **Annuler**/**Rétablir**.
- **Directives de dessin** :
  - `lineWidth = width`, `lineJoin/lineCap = "round"`, `strokeStyle = color`.
  - Flèche : petit triangle plein à l'extrémité (équivalent du `<marker>` de la
    maquette).
  - Texte : `font = bold ${size}px system-ui`; taille dérivée de l'épaisseur
    (`size = 14 + (width - 2) * 4` → 14 / 22 / 30 px) pour éviter un réglage
    supplémentaire en SP2a. (Découplage possible en SP2b.)
- **Forme « en cours »** : conservée dans un état séparé, redessinée par-dessus
  les formes validées, puis **poussée** dans `shapes` au relâchement (glisser) ou
  à la validation (`Entrée`).

### 5.1 Annuler / Rétablir

- `past: EditorState[]`, `future: EditorState[]`, profondeur bornée (**50**).
- **Pose d'une forme** → `past.push(étatAvant)`, `future = []`.
- **Annuler** → `future.push(étatCourant)`, `state = past.pop()`.
- **Rétablir** → `past.push(étatCourant)`, `state = future.pop()`.
- Snapshot = copie **superficielle du tableau** `shapes` (formes immuables →
  suffisant, pas de clone profond).
- Raccourcis : `Ctrl+Z` / `Ctrl+Y` (et `Ctrl+Shift+Z`).

---

## 6. Export

### 6.1 Front → Rust (pont binaire)

Le front produit un PNG à la **résolution native** :

```ts
async function canvasToPngBytes(canvas: HTMLCanvasElement): Promise<Uint8Array> {
  const blob = await new Promise<Blob>((res) => canvas.toBlob((b) => res(b!), "image/png"));
  return new Uint8Array(await blob.arrayBuffer());
}
```

Puis `invoke("copy_edited_image", bytes)` / `invoke("save_edited_image", bytes)`.

Côté Rust, la commande reçoit le corps **brut** :

```rust
#[tauri::command]
pub fn copy_edited_image(app: tauri::AppHandle, request: tauri::ipc::Request) -> AppResult<()> {
    let tauri::ipc::InvokeBody::Raw(png) = request.body() else {
        return Err(AppError::Message("Corps de requête binaire attendu.".into()));
    };
    // png : &Vec<u8> → image::load_from_memory → CaptureImage → clipboard::copy_image
}

#[tauri::command]
pub fn save_edited_image(app: tauri::AppHandle, request: tauri::ipc::Request) -> AppResult<String> {
    // png → DynamicImage → storage::encode(dest, settings.format) → renvoie le chemin
}
```

> `AppHandle` est **injecté** par Tauri (pas lu dans le payload) : il cohabite avec
> `Request`. À confirmer au premier build ; repli documenté en §6.4.

### 6.2 Copier

- `image::load_from_memory(&png)` → `DynamicImage` → `to_rgba8()`.
- Construire un `CaptureImage { width, height, pixels }` attendu par
  `clipboard::copy_image`.
- ⚠️ **`clipboard::copy_image` attend du BGRA** (les pixels GDI sont BGRA, écrits
  tels quels dans un DIB 32 bits). Or `to_rgba8()` renvoie du **RGBA** → il faut
  **échanger les canaux R↔B** avant l'appel. Helper pur :
  `rgba_to_capture_image(width, height, &rgba) -> CaptureImage` (testable).

### 6.3 Enregistrer

- `image::load_from_memory(&png)` → `DynamicImage`.
- Nom horodaté via `storage::naming` (`file_name(timestamp(), extension(fmt))`).
- `dest = PathBuf::from(settings.save_dir).join(nom)` → `storage::encode(&img, &dest, settings.format)`.
- Renvoie le chemin (`String`) → toast « Enregistré ✓ <nom> » dans l'éditeur.

> Le PNG produit par le canvas sert **d'entrée** ; `storage::encode` ré-encode
> vers le format choisi dans les réglages (JPEG/WebP inclus).

### 6.4 Repli (si `Request` + `AppHandle` pose problème)

Passer les octets en **tableau JSON** (`Vec<u8>` en argument normal) :
`invoke("save_edited_image", { png: Array.from(bytes) })`. Plus volumineux
(~4× la taille) mais sans `Request`. À trancher **uniquement** si le pont brut
échoue ; sinon on garde le binaire.

---

## 7. Fichiers touchés

| Fichier | Nature | Rôle |
|---|---|---|
| `src-tauri/tauri.conf.json` | modif | fenêtre `editor` |
| `src-tauri/src/editor.rs` | **nouveau** | `open`/`hide`, helpers d'export purs (`rgba_to_capture_image`, décodage) + tests |
| `src-tauri/src/commands.rs` | modif | `open_editor`, `hide_editor`, `copy_edited_image`, `save_edited_image` |
| `src-tauri/src/events.rs` | modif | `pub const EDITOR_OPENED: &str = "editor-opened";` |
| `src-tauri/src/lib.rs` | modif | `mod editor;` + enregistrement des 4 commandes |
| `src/windows/EditorWindow.tsx` | **nouveau** | UI éditeur (barre d'outils, canvas, pied de page) |
| `src/lib/editor/shapes.ts` | **nouveau** | types + géométrie pure |
| `src/lib/editor/draw.ts` | **nouveau** | rendu canvas |
| `src/lib/tauri.ts` | modif | `openEditor`, `hideEditor`, `copyEditedImage`, `saveEditedImage` |
| `src/main.tsx` | modif | routage `label === "editor"` → `<EditorWindow />` |
| `src/windows/PreviewWindow.tsx` | modif | câbler le bouton **« Annoter »** (aujourd'hui désactivé) |

---

## 8. Périmètre

**Inclus (SP2a)**
- Fenêtre éditeur ; Flèche · Rectangle · Ellipse · Texte ; 5 couleurs ;
  épaisseur (2/4/6) ; Annuler/Rétablir ; Copier ; Enregistrer ; Annuler/Fermer.

**Reporté (SP2b)**
- **Stylo libre** (trait main levée, polyligne lissée).
- **Recadrage** de l'image source.
- **Zoom** (affichage, pas seulement « contain »).

**Hors périmètre (SP2 entier)**
- Épinglage, capture défilante, pipette, OCR, flou/pixellisation, vidéo/GIF.

---

## 9. Tests & vérification

**Rust — tests unitaires (sans WebView)**
- `rgba_to_capture_image` : taille correcte, **canaux R↔B échangés**, alpha ignoré/forcé.
- Décodage PNG → `DynamicImage` d'une image de test encodée en mémoire.
- Nommage (déjà couvert par `storage::naming`) : réutilisation, aucun test neuf.

**Front**
- `npx tsc --noEmit` → 0 erreur.
- **Contrôle manuel** (aucun runner front dans le projet — Vitest volontairement
  non ajouté, YAGNI) :
  1. Capture écran → « Annoter » → l'éditeur s'ouvre avec l'image.
  2. Poser flèche, rectangle, ellipse, texte ; changer couleur + épaisseur.
  3. `Ctrl+Z` ×n puis `Ctrl+Y` → état correct.
  4. **Copier** → coller dans Paint → annotations présentes, bonnes couleurs.
  5. **Enregistrer** → vérifier le fichier dans `settings.save_dir`, format respecté.
  6. Fermer → réouvrir une capture → canvas repart à vide.

**Windows obligatoire** pour `cargo`/`tauri dev` : WSL ne compile pas le natif.

---

## 10. Prérequis & risques

| Risque | Mitigation |
|---|---|
| `Request` + `AppHandle` non combinables | Repli §6.4 (octets en tableau JSON). |
| Perf canvas sur grande image (ex. 4K) | Rendu unique idempotent ; pas de boucle d'animation. Undo borné (50). |
| Image chargée en retard (asset protocol) | `onload` de l'`<img>` avant `render` ; canvas vide en attendant. |
| Écart de couleur presse-papier | Helper `rgba_to_capture_image` **testé** (swap R↔B). |
| JPEG sans alpha | `storage::encode` gère déjà la conversion RGBA→RGB. |
| Précision du mapping pointeur | Calcul par `getBoundingClientRect` (pas de coordonnées globales). |

---

## 11. Note d'architecture

L'éditeur suit **le pattern multi-fenêtres déjà en place** (fenêtre dédiée
préchargée, événement avant affichage, `main.tsx` route sur le `label`). Aucune
nouvelle dépendance : `image` est déjà là, `clipboard` et `storage` sont
réutilisés. Le front reste volontairement **sans framework d'état ni moteur de
rendu** (ni Konva, ni Fabric) : un canvas + un tableau de formes suffisent pour
SP2a et gardent le code lisible.
