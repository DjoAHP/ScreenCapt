# ScreenCapt — SP1 (Socle) — Roadmap d'implémentation

> **For agentic workers:** Ce document est la **roadmap** de SP1. Avant chaque
> jalon, produire les **étapes détaillées** (avec code complet, approche TDD
> quand pertinent, commandes exactes et résultats attendus) dans un plan dédié,
> puis implémenter **uniquement après accord explicite**.

**Goal :** Livrer le socle fonctionnel de ScreenCapt : capturer (écran, fenêtre,
zone), copier automatiquement, prévisualiser, enregistrer, déclencher par
raccourci global et piloter depuis un tray — sous Windows.

**Architecture :** Frontend React/Tailwind (fenêtres Tauri) au-dessus d'un
backend Rust exposant des commandes minces. La capture passe par un **trait
`Capturer`** (implémentation GDI d'abord pour un chemin de bout en bout rapide,
puis WGC derrière le même trait). Les images transitent par **fichiers**
(jamais base64).

**Tech Stack :** React, TypeScript, Vite, Tailwind CSS, Tauri 2, Rust
(`windows`, `image`), plugins Tauri officiels, SQLite (`rusqlite`).

**Environnement :** code sous **WSL** ; `npm run tauri dev` / `build` sous
**Windows (PowerShell)**.

---

## Découpage (jalons)

| Jalon | Objet | Dépend de |
|---|---|---|
| A | Fondations (app qui démarre) | — |
| B | Socle système (réglages, tray, instance unique) | A |
| C | Capture écran (chemin vertical minimal) | A |
| D | Aperçu flottant & raccourci global | B, C |
| E | Enregistrement & réglages UI | D |
| F | Capture de fenêtre | C |
| G | Capture de zone (overlay gelé) | C, D |
| H | Bibliothèque — base (SQLite) | C |

L'ordre recommandé : **A → C → D → E** pour un premier flux complet (*capture
écran → copie → aperçu → enregistrement → raccourci*), puis **B**, **F**, **G**,
**H**.

---

## Jalon A — Fondations

**A1. Scaffold frontend** — Vite + React + TypeScript + Tailwind.
- Fichiers : `package.json`, `vite.config.ts`, `src/main.tsx`, `src/App.tsx`,
  `tailwind.config.js`, `src/index.css`.
- Vérif : `npm run dev` sert une page stylée → OK.

**A2. Scaffold Tauri 2 + Rust** — Initialiser `src-tauri/`.
- Fichiers : `src-tauri/Cargo.toml`, `src-tauri/tauri.conf.json`,
  `src-tauri/src/main.rs`.
- Vérif : `npm run tauri dev` (PowerShell) ouvre la fenêtre → OK.

**A3. Ossature Rust + `error.rs` + commande `ping`.**
- Fichiers : `src-tauri/src/{main.rs, commands.rs, events.rs, error.rs}`.
- Vérif : `invoke("ping")` renvoie `"pong"` (affiché dans le front).

**A4. Commit** initial (`chore: scaffold ScreenCapt (Vite + Tauri 2)`).

## Jalon B — Socle système

**B1. Réglages** via `tauri-plugin-store` (`settings.rs`) : dossier de
sauvegarde, format par défaut, raccourcis. Commandes `get_settings` /
`set_settings`.
- Vérif : valeurs persistées entre deux lancements.

**B2. Tray** (`tray.rs`) : icône + menu *Zone · Fenêtre · Écran · Ouvrir ·
Préférences · Quitter*.
- Vérif : le menu s'affiche et « Quitter » ferme l'app.

**B3. Instance unique** (`tauri-plugin-single-instance`) : une 2ᵉ instance
ramène la fenêtre existante.
- Vérif : lancer deux fois → une seule fenêtre.

## Jalon C — Capture écran (chemin vertical minimal)

**C1. `capture/monitor.rs`** : énumération des moniteurs, rects, DPI, moniteur
sous le curseur (`GetCursorPos` + `MonitorFromPoint`).
- Vérif : commande `list_monitors` renvoie la liste correcte (test multi-DPI).

**C2. `capture/screen.rs`** (impl. GDI) derrière le trait `Capturer` :
capture du moniteur → `CaptureImage { pixels, width, height }`.
- Vérif : dimensions correctes, image **non noire**.

**C3. `export.rs`** : encodage **PNG** via `image` crate → écriture fichier.
- Vérif : fichier lisible, dimensions correctes.

**C4. Commande `capture_screen`** : capture → encode PNG → écrit fichier →
renvoie `CaptureResult { path, width, height }`.
- Vérif : fichier présent sur le disque.

**C5. `clipboard.rs`** : copie de l'image vers le presse-papier.
- Vérif : collage dans Paint fonctionne.

## Jalon D — Aperçu flottant & raccourci global

**D1. Fenêtre `preview`** : petite fenêtre Tauri sans décorations, *always on
top*, affichant l'image via `convertFileSrc(path)`.
- Vérif : l'image s'affiche après une capture.

**D2. Actions de l'aperçu** : Enregistrer · Annoter (placeholder SP2) ·
Épingler (SP4) · Fermer.
- Vérif : Fermer ferme l'aperçu.

**D3. Raccourci global** (`hotkeys.rs`, plugin `global-shortcut`) → capture
écran + ouverture de l'aperçu. Événement `capture-completed`.
- Vérif : appui sur le raccourci → capture + aperçu.

**D4. Finitions** : fermeture auto de l'aperçu (délai / `Échap`), badge
« Copié ✓ », exclusion des fenêtres via `WDA_EXCLUDEFROMCAPTURE`.
- Vérif : l'aperçu n'apparaît pas dans une capture.

## Jalon E — Enregistrement & réglages UI ✅ (terminé le 2026-12-01)

> Plan détaillé : `docs/superpowers/plans/2026-12-01-screencapt-sp1-jalon-e.md`
> (découpé en E1…E6 ; le découpage E1/E2/E3 ci-dessous reste la référence
> fonctionnelle). Écarts assumés : `save_capture` **encode** au format choisi et
> nomme `ScreenCapt-AAAAMMJJ-HHMMSS.<ext>` ; les « captures récentes » lisent le
> **dossier** d'enregistrement (la base `list_captures` reste au jalon H) ; le
> raccourci de capture d'écran est ré-appliqué à chaud depuis les Préférences.

**E1. Commande `save_capture`** ✅ : encode vers le dossier configurable, nom
`ScreenCapt-AAAAMMJJ-HHMMSS.<ext>`, format PNG/JPEG/WebP (réglable).
- Vérif : fichier enregistré au bon endroit, au bon format.

**E2. Fenêtre principale (`main`) — Accueil** ✅ : navigation (Accueil · Bibliothèque ·
Préférences), cartes de capture rapide, captures récentes (scan du dossier).
- Vérif : maquette reproduite visuellement.

**E3. Préférences** ✅ : formulaire dossier / format / raccourcis (via `settings`) ;
dossier et raccourci appliqués à chaud (scope `asset://` + `hotkeys::apply`).
- Vérif : modifications persistées et appliquées.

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

## Jalon H — Bibliothèque (base) ✅ (terminé le 2026-12-01)

> Plan détaillé : `docs/superpowers/plans/2026-12-01-screencapt-sp1-jalon-h.md`.
> Écarts assumés : l'Accueil **continue de lire le dossier** (la base est la
> source de vérité en écriture, branchée à l'UI en SP3) ; aucun « backfill » des
> captures déjà présentes sur le disque.

**H1. `storage/db.rs`** ✅ (SQLite) : schéma `captures`, insertion au mieux dans
`save_capture`, index `created_at`.
- Vérif : une ligne est créée par capture **enregistrée**.

**H2. Commande `list_captures(limit, offset, query)`** ✅ (métadonnées, filtre
`LIKE` sur le nom).
- Vérif : renvoie les captures indexées, triées de la plus récente à la plus
  ancienne.

> La **fenêtre Bibliothèque complète** (grille, recherche, réédition) relève de
> **SP3**.

---

## Critères d'acceptation de SP1

- Capturer **écran**, **fenêtre** et **zone** depuis des raccourcis globaux.
- **Copie automatique** + **aperçu flottant** fonctionnels.
- **Enregistrement** dans un dossier configurable, au format choisi.
- **Tray** opérationnel, **instance unique**, **réglages** persistants.
- Aucune fenêtre de l'app capturée par elle-même.
- Comportement correct en **multi-écrans** et **DPI mixte**.

---

## Répartition SP1 / plus tard

| Dans SP1 | Plus tard |
|---|---|
| Capture écran / fenêtre / zone | Capture différée (SP1.5) |
| Copie auto, aperçu, enregistrement | Éditeur complet (SP2) |
| Raccourcis, tray, réglages | |

> **Sous-projets retirés le 2026-12-02 (YAGNI)** : Bibliothèque (SP3),
> Flou/pixellisation (SP2.5), Épinglage / capture défilante / pipette (SP4).

---

## Processus d'exécution

1. **Avant chaque jalon** : produire ses étapes détaillées (code complet, TDD
   quand pertinent, commandes + sorties attendues) dans un plan dédié.
2. **Accord explicite** avant d'écrire du code.
3. **Un jalon = petits commits fréquents** ; vérification à chaque étape.
4. **Tests** : Rust (`cargo test`) pour la logique pure (géométrie, chemins,
   encodage) ; vérification **manuelle** pour ce qui dépend du système (capture,
   presse-papier, tray, hotkeys).
5. **Commits** clairs et atomiques.
