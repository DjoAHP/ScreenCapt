# ScreenCapt — Phase 3.1 : Architecture logicielle

- **Date** : 2026-11-30
- **Statut** : Validé (Phase 3.1)
- **Prérequis** : Phases 1 (produit) et 2 (analyse technique)
- **Objet** : organisation des modules, fenêtres, contrats IPC, schéma de base.

---

## A. Arborescence Rust (`src-tauri/src/`)

```
src-tauri/src/
├── main.rs            # bootstrap : plugins, state, tray, hotkeys, single-instance
├── commands.rs        # couche mince : commandes exposées au front
├── events.rs          # noms des événements émis vers le front
├── error.rs           # type d'erreur applicatif (Result maison)
├── capture/
│   ├── mod.rs         # service + trait Capturer
│   ├── screen.rs      # WGC CreateForMonitor + repli GDI
│   ├── window.rs      # WGC CreateForWindow + repli PrintWindow
│   └── monitor.rs     # énumération, rects, DPI, moniteur sous le curseur
├── overlay.rs         # gestion de la fenêtre overlay (créer/positionner/détruire)
├── hotkeys.rs         # raccourcis globaux par mode
├── tray.rs            # menu de l'icône système
├── clipboard.rs       # copie d'image vers le presse-papier
├── export.rs          # encodage PNG/JPEG/WebP (crate image)
├── storage/
│   ├── mod.rs         # Library (API haut niveau)
│   ├── db.rs          # SQLite : schéma + requêtes (retiré le 2026-12-02)
│   └── paths.rs       # %APPDATA%, dossier de captures
└── settings.rs        # réglages via tauri-plugin-store
```

**Principe** : un module = une responsabilité, frontière claire. `commands.rs`
est une **couche mince** (quasi sans logique) → la logique reste testable
indépendamment du webview.

### Interface clé (trait de capture)

```rust
pub struct CaptureImage {
    pub pixels: Vec<u8>, // RGBA
    pub width: u32,
    pub height: u32,
}

pub trait Capturer {
    fn capture_monitor(&self, monitor_id: u32) -> Result<CaptureImage, CaptureError>;
    fn capture_window(&self, hwnd: isize) -> Result<CaptureImage, CaptureError>;
}
```

Le **trait** `Capturer` permet de substituer l'implémentation (WGC, GDI de
repli, fake pour les tests) sans toucher au reste du code : c'est le principe
d'**inversion de dépendance**. Le reste du backend dépend du trait, pas de WGC.

---

## B. Contrats front ↔ back

### Commandes (front → Rust, `invoke`)

```ts
// src/lib/tauri.ts — signatures TypeScript
invoke<CaptureResult>("capture_screen");                   // écran du moniteur actif
invoke<CaptureResult>("capture_window");                   // fenêtre choisie au survol
invoke<CaptureResult>("start_region_capture");             // overlay + sélection
invoke<string>("save_capture", { path, format });          // renvoie le chemin final
invoke<void>("copy_capture_to_clipboard", { path });
invoke<CaptureMeta[]>("list_captures", { limit, offset, query });
invoke<Settings>("get_settings");
invoke<void>("set_settings", { settings });

// CaptureResult = { path: string, width: number, height: number }
```

### Événements (Rust → front, `emit`)

| Événement | Payload | Quand |
|---|---|---|
| `capture-completed` | `{ path, width, height }` | Capture prête (l'aperçu sait quoi afficher) |
| `region-cancelled` | — | L'utilisateur a annulé l'overlay |
| `settings-changed` | `{ settings }` | Réglages modifiés |

**Règle** : on transmet toujours un **chemin de fichier** (`path`), jamais les
pixels en base64.

---

## C. Fenêtres Tauri (labels)

| Label | Description | Propriétés |
|---|---|---|
| `main` | Fenêtre principale | redimensionnable, présente dans la barre des tâches |
| `overlay` | Sélection de zone | plein écran, sans décorations, *always on top*, hors barre des tâches |
| `preview` | Aperçu post-capture | petite, sans décorations, *always on top*, hors barre des tâches |
| `editor` | Éditeur | grande, *always on top* au lancement |

Toutes ces fenêtres sont **exclues des captures** via
`SetWindowDisplayAffinity(hwnd, WDA_EXCLUDEFROMCAPTURE)`.

---

## D. Schéma SQLite (v1)

> **Retiré le 2026-12-02.** La bibliothèque indexée (SQLite/`rusqlite`) a été
> supprimée : décision de ne pas la livrer. L'Accueil lit uniquement le dossier
> d'enregistrement. Cette section est conservée comme référence historique.

```sql
CREATE TABLE captures (
  id          INTEGER PRIMARY KEY AUTOINCREMENT,
  file_path   TEXT    NOT NULL,          -- chemin du fichier sur disque
  file_name   TEXT    NOT NULL,
  width       INTEGER NOT NULL,
  height      INTEGER NOT NULL,
  format      TEXT    NOT NULL,          -- 'png' | 'jpeg' | 'webp'
  source_app  TEXT,                      -- app capturée (nom de fenêtre)
  created_at  TEXT    NOT NULL           -- ISO 8601
);

CREATE INDEX idx_captures_created ON captures(created_at DESC);

-- Préparé pour SP3+ (tags/favoris), non utilisé en v1 :
-- ALTER TABLE captures ADD COLUMN is_favorite INTEGER DEFAULT 0;
```

Les **réglages** vivent dans `tauri-plugin-store` (fichier JSON dans
`%APPDATA%\ScreenCapt\`), **pas** dans la base.

---

## E. Flux de données (capture bout en bout)

```
1. Hotkey (Rust)     → capture::screen            → image en mémoire
2. Rust encode       → écrit le fichier (temp/final)
3. Rust              → insère une ligne dans `captures` (SQLite)
4. Rust crée `preview` → emit "capture-completed" { path }
5. Front             → affiche l'image via convertFileSrc(path)
6. [Copie auto] Rust → image au presse-papier
```

---

## F. Structure frontend (indicatif, affiné en 3.2/3.3)

```
src/
├── main.tsx / App.tsx        # point d'entrée
├── windows/                  # entrées par fenêtre (main, overlay, preview, editor)
├── features/
│   ├── capture/              # overlay de sélection, sélection gelée
│   ├── preview/              # aperçu flottant + actions
│   ├── editor/               # éditeur d'annotation
│   ├── library/              # historique, recherche (retiré le 2026-12-02)
│   └── settings/             # préférences
├── components/ui/            # design system (Button, Card, …)
├── lib/tauri.ts              # wrappers invoke / events
└── stores/                   # état partagé
```

---

## G. Points tranchés / restant ouverts

**Tranchés**
- Découpage modulaire Rust (couche `commands` mince).
- Trait `Capturer` (substitution d'implémentation).
- 4 fenêtres Tauri distinctes.
- Transfert d'images par chemin de fichier.
- SQLite pour la bibliothèque (retiré le 2026-12-02) ; réglages hors base.

**À affiner en 3.2 / 3.3**
- Design system (couleurs, typographie, composants).
- Maquettes des écrans.
- Choix exact des bibliothèques de state côté React (Zustand vs Context).
