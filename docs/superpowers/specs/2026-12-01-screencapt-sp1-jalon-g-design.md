# ScreenCapt — SP1 · Jalon G — Capture de zone — Spécification

> Statut : **conception validée** (à implémenter après plan détaillé et accord).
> Dépend de : jalon C (capture GDI), jalon D (aperçu, raccourci), jalon F
> (fenêtre `overlay`, `PickerState`).
> Dernière mise à jour : 2026-12-01.

---

## 1. Objectif

Permettre à l'utilisateur de capturer une **zone rectangulaire** de l'écran :
déclenchement (carte, raccourci `Ctrl+Shift+3`, tray) → l'écran est **gelé** et
affiché en plein moniteur → l'utilisateur trace un rectangle au glisser-souris →
au relâchement, la zone est **recadrée** puis traitée exactement comme les autres
captures : **copie automatique → aperçu flottant → enregistrement**.

Critère d'acceptation SP1 correspondant : « Capturer écran, fenêtre **et zone**
depuis des raccourcis globaux ».

---

## 2. Décisions cadrées (accord utilisateur)

| Sujet | Décision |
|---|---|
| Finition de l'UI de sélection | **Glisser-sélection simple** : rectangle tracé au clic maintenu, étiquette de dimensions, `Échap`/clic droit pour annuler. **Pas** de poignées ni de loupe (YAGNI). |
| Type d'overlay | **Overlay gelé** : l'écran est capturé au déclenchement et affiché en fond ; on sélectionne sur l'image figée, et on **recadre cette image**. Aucun flash, contenu garanti identique à la sélection. |
| Portée | **Un seul moniteur** — celui **sous le curseur** (cohérent avec F). Un glisser hors du moniteur est borné. |

---

## 3. Architecture

### 3.1 Réutilisation de la fenêtre `overlay`

On n'ajoute **pas** de nouvelle fenêtre Tauri. La fenêtre `overlay` (déclarée au
jalon F : transparente, sans décorations, *always on top*, cachée au démarrage)
est **réutilisée** en distinguant le mode côté backend :

```
PickerState(Mutex<Option<Picker>>)

Picker {
    monitor: MonitorInfo,          // moniteur figé à l'ouverture
    kind:    PickerKind,
}

PickerKind =
    Window                       // jalon F : sélection de fenêtre au survol
  | Region {                     // jalon G : sélection de zone
        image:   CaptureImage,   // écran gelé, en mémoire (BGRA)
        display: PathBuf,        // PNG temporaire affiché par l'overlay
    }
```

- Le mode `Window` conserve le comportement actuel de F (surlignage au survol,
  `window_target`, `confirm_window_pick`).
- Le mode `Region` porte l'image gelée en **mémoire** (pour un recadrage pur et
  rapide) **et** un PNG temporaire sur disque (pour l'affichage par la WebView,
  via `convertFileSrc` — même mécanisme que l'aperçu).

### 3.2 Sélection du mode côté front

Aucune commande « mode » dédiée : le composant overlay appelle `region_info()`.

- `null` → mode **fenêtre** → composant `WindowPicker`.
- objet `{ path, width, height, scale }` → mode **zone** → composant `RegionPicker`.

⚠️ **Point critique (correctif post-implémentation).** La fenêtre `overlay` est
**préchargée au démarrage** (créée cachée par `tauri.conf.json`) : son composant
React se **monte une seule fois**, au lancement. Un simple `useEffect(..., [])`
lirait donc le mode à ce moment-là (où l'état est vide) et le **figerait sur
« fenêtre » pour toute la session** — le mode zone ne s'afficherait jamais.

Solution retenue : le backend **émet l'événement `overlay-opened`** (`events.rs`)
à chaque `show` de l'overlay, et le front **relit `region_info()`** à chaque
réception. Voir §4.6 et §5.1.

### 3.3 Pourquoi un overlay gelé plutôt que transparent

- **Pas de course** entre le masquage de l'overlay et la capture : on ne
  re-capture jamais l'écran à la validation, on **recadre l'image déjà figée**.
- **Fidélité** : ce que l'utilisateur voit est exactement ce qui sera capturé.
- **Testabilité** : le recadrage devient une **fonction pure** (voir §5.1).

---

## 4. Composants backend (Rust)

### 4.1 `capture/region.rs` (nouveau) — logique pure, testable

- `normalize_rect(a: Point, b: Point, bounds: Size) -> Option<Rect>`
  Construit le rectangle à partir de deux points de glisser, quel que soit le
  sens du tracé (haut-gauche → bas-droite ou l'inverse), puis **borne** dans
  l'image. Renvoie `None` si le résultat est plus petit qu'un seuil
  (`MIN_SIDE`, voir §6).
- `crop(image: &CaptureImage, rect: Rect) -> CaptureImage`
  Recopie le sous-rectangle BGRA depuis le tampon mémoire (stride = `width * 4`).
  Aucune dépendance au système : entièrement testable.

### 4.2 `capture/encode.rs` — factorisation

- Nouvelle fonction `save_temp_png(image: &CaptureImage) -> AppResult<PathBuf>`
  (nom horodaté en nanosecondes dans `std::env::temp_dir()`).
- Le helper privé `write_temp_png` actuel de `commands.rs` **déménage** ici et
  devient un simple wrapper, réutilisé par écran, fenêtre **et** zone. Objectif :
  un seul point de vérité pour le PNG temporaire.

### 4.3 `overlay.rs` — étendu

Renommages / ajouts :

- `show_window(app)` — correspond à `show` actuel (mode `Window`).
- `show_region(app)` — capture le moniteur sous le curseur (`capture::active_image`),
  écrit le PNG temporaire, **mémorise** `CaptureImage` + `display`, puis
  **positionne et affiche** l'overlay (même code de placement que F), titre
  « Sélection de zone ».
- `region_info(app) -> AppResult<Option<RegionInfo>>` où
  `RegionInfo { path: String, width: i32, height: i32, scale: f64 }`.
- `confirm_region(app, rect: LogicalRect)` :
  1. prend l'état `Region` (met l'état à `None`) ;
  2. convertit **logique → physique** via `monitor.scale` ;
  3. `hide(app)` (ferme l'overlay) ;
  4. `region::crop` de l'image en mémoire ;
  5. flux commun : copie presse-papier (tolérante à l'échec) → `save_temp_png` →
     `preview::show(app, &result, &monitor)`.
- `hide(app)` — inchangé (remet l'état à `None`, cache la fenêtre).
- `target(app)` — renvoie `None` si le mode n'est pas `Window` (le sélecteur de
  fenêtre ne « voit » rien en mode zone).

### 4.4 `commands.rs` — points d'entrée

- `pick_region(app)` → `overlay::show_region`.
- `region_info(app)` → `overlay::region_info`.
- `confirm_region(app, rect)` → `overlay::confirm_region`.
- `cancel_pick(app)` → `overlay::hide`. **Décision explicite** : `cancel_pick`
  **remplace** `cancel_window_pick` (commun aux deux modes). Le front
  (`OverlayWindow.tsx`) est mis à jour pour l'appeler ; `cancel_window_pick`
  n'est pas conservé.

> Le flux « copie auto → aperçu » de zone est **identique** à
> `capture_screen_and_show` / `capture_window_and_show` : il réutilise
> `clipboard::copy_image`, `encode::save_temp_png` et `preview::show`.

### 4.5 Déclencheurs

- `hotkeys.rs` : `MODE_REGION` → `overlay::show_region`. `set_settings` applique
  désormais **les trois** raccourcis (`screen`, `window`, `region`).
- `tray.rs` : entrée « Zone » **activée** → `overlay::show_region`.
- `lib.rs` : commandes `pick_region`, `region_info`, `confirm_region` enregistrées.

### 4.6 `events.rs` — événement `overlay-opened`

- Nouvelle constante `OVERLAY_OPENED = "overlay-opened"`.
- Émis par `overlay::reveal` (appelé par `show_window` **et** `show_region`)
  **après** l'affichage et le focus : le front relit alors son mode.

Ce mécanisme est la conséquence directe du préchargement de la fenêtre `overlay`
(voir §3.2) : sans lui, le mode serait figé au premier montage.

---

## 5. Composants frontend

### 5.1 `windows/OverlayWindow.tsx` — aiguillage

Au montage **et à chaque ouverture** (événement `overlay-opened`) : `regionInfo()`.

- `null` → rend `WindowPicker` (comportement F).
- non `null` → rend `<RegionPicker info={...} />`.

Le composant s'abonne via `listen("overlay-opened", refresh)` : c'est ce qui
corrige le mode figé au montage (voir §3.2).

### 5.2 `windows/RegionPicker.tsx` (nouveau)

- Affiche l'image gelée **plein cadre** via `convertFileSrc(info.path)`.
- `mousedown` → point de départ ; `mousemove` → rectangle courant + **étiquette
  « W × H px »** (dimensions **physiques** = logique × `info.scale`) ; `mouseup`
  → si ≥ seuil, `confirmRegion(rectLogique)`, sinon **réinitialise** la sélection.
- `Échap` et clic droit → `cancelPick()`.
- Rendu : voile sombre hors sélection (comme F) + contour accent sur la sélection.

### 5.3 Câblage UI

- `lib/tauri.ts` : `pickRegion()`, `regionInfo()`, `confirmRegion(rect)`, types
  `RegionInfo` et `LogicalRect`.
- `views/HomeView.tsx` : carte « **Zone** » **activée** (aujourd'hui inerte) →
  `pickRegion()`.
- `views/PreferencesView.tsx` : libellé du raccourci Zone « appliqué immédiatement ».

---

## 6. Flux nominal & cas limites

1. **Déclenchement** → capture du moniteur sous le curseur **avant** d'afficher
   l'overlay ⇒ l'overlay (et l'aperçu) **n'y figurent jamais**.
2. **Glisser** → au relâchement :
   - rectangle **< `MIN_SIDE`** (≈ 4 px physiques) → **on reste** dans l'overlay,
     sélection réinitialisée (clic accidentel) ;
   - sinon → `confirm_region`.
3. **Annulation** : `Échap`, clic droit → `cancel_pick` ; rien n'est capturé.
4. **Erreurs** :
   - échec de la capture initiale → **pas d'overlay**, erreur remontée au front ;
   - copie presse-papier impossible → journalisée (`eprintln!`), l'aperçu continue
     (comme F) ;
   - `region_info` demandé hors mode zone → `None` (jamais une erreur).
5. **Portée & DPI** : un seul moniteur (celui sous le curseur). La conversion
   logique → physique utilise `monitor.scale`. Le glisser est **borné** à l'image.

---

## 7. Tests & vérifications

### 7.1 Tests Rust (logique pure)

- `capture::region::normalize_rect` : tracé dans les 4 sens, bornage aux limites
  de l'image, rectangle sous le seuil → `None`.
- `capture::region::crop` : dimensions et contenu du sous-rectangle.
- Aucune régression : les **15** tests existants restent verts.

### 7.2 Vérification manuelle (Windows)

- `cargo test` (attendu : 15 + les nouveaux) puis `npm run tauri dev` :
  carte Zone, raccourci `Ctrl+Shift+3`, tray ; glisser → aperçu de la zone ;
  `Échap`/clic droit → annulation ; écran à **150 %** (DPI) → sélection précise.
- `npm run build` : `tsc` silencieux + `vite build` → `dist/`.

---

## 8. Hors périmètre (assumé)

- Poignées de réglage et loupe/guides magnétiques (reportés).
- Sélection à cheval sur plusieurs moniteurs.
- Repli WGC pour les fenêtres accélérées GPU (jalon distinct).
- Exclusion `WDA_EXCLUDEFROMCAPTURE` de la fenêtre principale : comportement
  **hérité** des captures écran existantes, non traité ici.
