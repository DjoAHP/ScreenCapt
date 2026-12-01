# Jalon E — Enregistrement & réglages UI — Plan d'implémentation

> **For agentic workers:** étapes en cases à cocher (`- [ ]`). Implémenter
> **une tâche à la fois**, valider, puis commiter. Environnement : **code sous
> WSL**, **build / `tauri dev` / `cargo test` sous Windows (PowerShell)**.

**Goal :** transformer l'écran de vérification du jalon C en la **vraie fenêtre
principale** de ScreenCapt, et rendre l'enregistrement **utile** : format choisi
(PNG/JPEG/WebP), nom de fichier lisible et triable, dossier configurable,
raccourcis modifiables et appliqués à chaud.

**Architecture :** deux axes indépendants.
1. **Backend** — un nouveau module `storage` (nommage + encodage + lecture des
   captures récentes) appelé par les commandes `save_capture` et
   `list_recent_captures`. `set_settings` devient le point d'application des
   réglages : il persiste, **autorise le dossier** pour le protocole `asset://`
   et **réenregistre le raccourci**.
2. **Frontend** — `src/App.tsx` (écran de test du jalon C) est remplacé par une
   **coquille** `MainWindow` (barre latérale + routage d'onglets) et trois vues :
   `HomeView` (Accueil), `PreferencesView` (Préférences) et `LibraryView`
   (placeholder SP3).

**Tech stack :** Tauri 2.13, React 19, `image` 0.25 (features `png`, `jpeg`,
`webp`), `windows` 0.62 (`GetLocalTime`), `tauri-plugin-global-shortcut` 2.4,
`@tauri-apps/api` (`core` → `invoke`, `convertFileSrc`).

**Prérequis à vérifier (PowerShell) :** `rustc --version` → **≥ 1.94** ; si
`cargo test` se plaint de `../dist` manquant, lancer `npm run build` **une fois**.

**Hors périmètre de ce jalon :** capture **fenêtre** (F) et **zone** (G),
**éditeur d'annotation** (SP2), **épinglage** (SP4), **vraies vignettes**
(nos vignettes affichent l'image complète redimensionnée en CSS),
**bibliothèque SQLite** et `list_captures` (H2), **sélecteur de dossier natif**
(on saisit le chemin dans un champ texte) et la **barre flottante des modes**.

---

## Décisions de conception

| Sujet | Décision | Raison |
|---|---|---|
| Nommage | `ScreenCapt-AAAAMMJJ-HHMMSS.<ext>` (extension `jpg` pour JPEG) | Triable et lisible ; `-` sépare date et heure ; l'extension suit le format réel |
| Heure locale | `GetLocalTime` (crate `windows`, feature `Win32_System_SystemInformation`) | Exact (fuseau + heure d'été) et **sans nouvelle dépendance** ; `chrono`/`time` seraient des crates de plus pour un seul `format!` |
| Encodage | Encodeurs explicites (`PngEncoder`, `JpegEncoder::new_with_quality(…, 90)`, `WebPEncoder::new_lossless`) | On contrôle la qualité ; WebP de `image` est **lossless uniquement** (assumé v1) |
| Erreurs d'image | `impl From<image::ImageError> for AppError` → `AppError::Message` | Permet `?` partout sans toucher au contrat `{ kind, message }` du front |
| `save_capture` | Relit le PNG temporaire (`image::open`) puis réencode vers le format choisi | Le disque est la seule source de vérité ; un cache mémoire serait un état à maintenir (YAGNI) |
| Captures récentes | `list_recent_captures` **scanne `settings.save_dir`** (`image_dimensions` ne lit que l'en-tête) | Évite d'anticiper le jalon H (SQLite) ; simple et suffisant |
| Vignettes | `<img src={convertFileSrc(path)}>` + `object-cover` en CSS | Pas de génération de miniatures côté Rust ; optimisable plus tard |
| Dossier & protocole `asset://` | `app.asset_protocol_scope().allow_directory(dir, true)` à chaque `set_settings` | Le `scope` statique de `tauri.conf.json` ne couvre pas un dossier choisi hors `$PICTURE` |
| Raccourcis | `hotkeys::apply(app, accélérateur)` : `unregister` de l'ancien puis `on_shortcut` du nouveau | L'API refuse un doublon ; `apply` reste idempotent (no-op si inchangé) |
| Sélecteur de dossier | Champ texte (pas de `tauri-plugin-dialog`) | Une dépendance de moins ; le dialogue natif pourra venir avec la refonte des Préférences |
| Version affichée | Libellé statique `v0.1 · SP1` dans la barre latérale | Évite d'ajouter une permission `core:app` juste pour un texte |

---

## Structure des fichiers

| Fichier | Action | Tâche |
|---|---|---|
| `src-tauri/src/storage/mod.rs` | **Créer** : `extension()`, `encode()` | E1 |
| `src-tauri/src/storage/naming.rs` | **Créer** : `timestamp()`, `file_name()` | E1 |
| `src-tauri/src/storage/recent.rs` | **Créer** : `CaptureFile`, `list()` | E2 |
| `src-tauri/src/error.rs` | Modifier : `From<image::ImageError>` | E1 |
| `src-tauri/Cargo.toml` | Modifier : features `jpeg`, `webp`, `Win32_System_SystemInformation` | E1 |
| `src-tauri/src/commands.rs` | Modifier : `save_capture` (format), `list_recent_captures`, `set_settings` (application) | E1, E2, E5 |
| `src-tauri/src/hotkeys.rs` | Modifier : état `Hotkeys` + `apply()` | E5 |
| `src-tauri/src/lib.rs` | Modifier : `mod storage`, nouvelles commandes | E1, E2 |
| `src/lib/tauri.ts` | Modifier : `listRecentCaptures`, type `CaptureFile` | E2 |
| `src/main.tsx` | Modifier : `main` → `MainWindow` | E3 |
| `src/windows/MainWindow.tsx` | **Créer** : coquille + routage d'onglets | E3 |
| `src/components/Sidebar.tsx` | **Créer** : navigation latérale | E3 |
| `src/views/HomeView.tsx` | **Créer** : capture rapide + captures récentes | E4 |
| `src/views/PreferencesView.tsx` | **Créer** : dossier / format / raccourcis | E5 |
| `src/views/LibraryView.tsx` | **Créer** : placeholder (SP3) | E6 |
| `src/App.tsx` | **Supprimer** (remplacé par `MainWindow`) | E3 |

**Non modifié volontairement :** `src/windows/PreviewWindow.tsx` (l'aperçu n'a
pas besoin du format : il enregistre via `save_capture`, qui lit `settings`),
`src-tauri/src/events.rs`, `src-tauri/tauri.conf.json`.

---

## Task E1 — Module `storage` : nommage + encodage selon le format

Rend `save_capture` réellement utile : nom lisible et conversion vers le format
choisi. La partie **pure** (`file_name`) est testée ; `encode` est validé à
l'œil (ouverture du fichier produit).

**Files :**
- Create: `src-tauri/src/storage/mod.rs`
- Create: `src-tauri/src/storage/naming.rs`
- Modify: `src-tauri/src/error.rs`
- Modify: `src-tauri/Cargo.toml`
- Modify: `src-tauri/src/commands.rs`
- Modify: `src-tauri/src/lib.rs`

- [ ] **Step 1 : Créer le module de nommage avec ses tests**

Créer `src-tauri/src/storage/naming.rs` :

```rust
//! Fabrication du nom de fichier des captures (jalon E1).
//!
//! L'horodatage est **local** (fuseau et heure d'été de l'utilisateur) et
//! formaté `AAAAMMJJ-HHMMSS` : il trie correctement en ordre lexicographique,
//! ce qui rend le dossier lisible dans l'Explorateur Windows.
//!
//! On lit l'heure via l'API Windows `GetLocalTime` plutôt que d'ajouter
//! `chrono`/`time` : le crate `windows` est déjà une dépendance du projet.

/// Horodatage local au format `AAAAMMJJ-HHMMSS`.
pub fn timestamp() -> String {
    // `GetLocalTime` est une fonction Win32 : elle est `unsafe` car elle
    // traverse la frontière FFI. Aucun pointeur n'est manipulé ici, donc
    // l'appel est sûr en pratique.
    let t = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };

    format!(
        "{:04}{:02}{:02}-{:02}{:02}{:02}",
        t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond
    )
}

/// Nom de fichier complet : `ScreenCapt-<horodatage>.<extension>`.
pub fn file_name(timestamp: &str, extension: &str) -> String {
    format!("ScreenCapt-{timestamp}.{extension}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_name_is_prefixed_and_keeps_the_extension() {
        assert_eq!(
            file_name("20261201-183045", "png"),
            "ScreenCapt-20261201-183045.png"
        );
    }

    #[test]
    fn timestamp_has_the_expected_shape() {
        let ts = timestamp();
        // 8 chiffres + '-' + 6 chiffres.
        assert_eq!(ts.len(), 15);
        assert_eq!(&ts[8..9], "-");
        assert!(
            ts.chars()
                .enumerate()
                .all(|(i, c)| i == 8 || c.is_ascii_digit()),
            "horodatage inattendu : {ts}"
        );
    }
}
```

- [ ] **Step 2 : Créer le module d'encodage**

Créer `src-tauri/src/storage/mod.rs` :

```rust
//! Enregistrement des captures sur le disque (jalon E1).
//!
//! Le module sépare deux responsabilités pour rester testable sans WebView :
//! - `naming` : fabriquer le nom de fichier (`naming.rs`) ;
//! - `recent` : relire les captures déjà enregistrées (ajouté en E2).
//!
//! `encode` convertit l'image en mémoire vers le format d'export choisi.

pub mod naming;

use std::path::Path;

use image::codecs::jpeg::JpegEncoder;
use image::codecs::png::PngEncoder;
use image::codecs::webp::WebPEncoder;
use image::{DynamicImage, ExtendedColorType, ImageEncoder};

use crate::error::AppResult;
use crate::settings::ExportFormat;

/// Qualité JPEG (0-100) : 90 = bon compromis lisibilité / poids.
const JPEG_QUALITY: u8 = 90;

/// Extension de fichier associée à un format d'export.
///
/// On utilise `jpg` (et non `jpeg`) : c'est l'extension que Windows associe
/// aux visionneuses d'images par défaut.
pub fn extension(format: ExportFormat) -> &'static str {
    match format {
        ExportFormat::Png => "png",
        ExportFormat::Jpeg => "jpg",
        ExportFormat::Webp => "webp",
    }
}

/// Écrit `image` dans le fichier `dest`, au format demandé.
///
/// Les encodeurs sont explicites (plutôt que
/// `DynamicImage::save_with_format`) pour maîtriser la qualité JPEG, et parce
/// que JPEG n'accepte pas la couche alpha : on convertit donc explicitement
/// les pixels vers le bon type de couleur avant d'encoder.
pub fn encode(image: &DynamicImage, dest: &Path, format: ExportFormat) -> AppResult<()> {
    let writer = std::io::BufWriter::new(std::fs::File::create(dest)?);

    match format {
        ExportFormat::Png => {
            let pixels = image.to_rgba8();
            PngEncoder::new(writer).write_image(
                pixels.as_raw(),
                pixels.width(),
                pixels.height(),
                ExtendedColorType::Rgba8,
            )?;
        }
        ExportFormat::Jpeg => {
            let pixels = image.to_rgb8();
            JpegEncoder::new_with_quality(writer, JPEG_QUALITY).write_image(
                pixels.as_raw(),
                pixels.width(),
                pixels.height(),
                ExtendedColorType::Rgb8,
            )?;
        }
        ExportFormat::Webp => {
            let pixels = image.to_rgba8();
            WebPEncoder::new_lossless(writer).write_image(
                pixels.as_raw(),
                pixels.width(),
                pixels.height(),
                ExtendedColorType::Rgba8,
            )?;
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extensions_follow_the_windows_conventions() {
        assert_eq!(extension(ExportFormat::Png), "png");
        assert_eq!(extension(ExportFormat::Jpeg), "jpg");
        assert_eq!(extension(ExportFormat::Webp), "webp");
    }
}
```

- [ ] **Step 3 : Convertir les erreurs d'image en `AppError`**

Dans `src-tauri/src/error.rs`, **après** le bloc
`impl From<std::io::Error> for AppError { … }` :

```rust
// Conversion automatique : permet d'utiliser `?` sur les opérations
// d'encodage d'image (module `storage`).
impl From<image::ImageError> for AppError {
    fn from(e: image::ImageError) -> Self {
        AppError::Message(format!("Erreur d'image : {e}"))
    }
}
```

> **Pourquoi `Message` et pas une variante dédiée ?** Le front ne consomme que
> `{ kind, message }` ; le texte de `ImageError` est déjà explicite. Ajouter une
> variante obligerait à étendre la sérialisation dans `Serialize` pour un gain
> nul (YAGNI).

- [ ] **Step 4 : Activer les features d'image et le module Win32 d'heure locale**

Dans `src-tauri/Cargo.toml` :

1. Dépendance `image` (activer JPEG et WebP) :

```toml
# Décodage/encodage d'images (PNG, JPEG, WebP). On n'active que ce qui est utile.
image = { version = "0.25", default-features = false, features = ["png", "jpeg", "webp"] }
```

2. Dépendance `windows` (ajouter `Win32_System_SystemInformation` pour `GetLocalTime`) :

```toml
windows = { version = "0.62", features = [
  "Win32_Foundation",
  "Win32_Graphics_Gdi",
  "Win32_System_DataExchange",
  "Win32_System_Memory",
  "Win32_System_Ole",
  "Win32_System_SystemInformation",
  "Win32_UI_HiDpi",
  "Win32_UI_WindowsAndMessaging",
] }
```

- [ ] **Step 5 : Réécrire `save_capture` pour respecter le format**

Dans `src-tauri/src/commands.rs`, **remplacer** la commande `save_capture` par :

```rust
/// Enregistre la capture `path` dans le dossier configuré et renvoie le chemin
/// final.
///
/// Le PNG temporaire produit par la capture est **relu puis réencodé** au format
/// choisi dans les réglages (`settings.format`). On perd un aller-retour disque
/// mais on évite de maintenir un cache d'images en mémoire.
#[tauri::command]
pub fn save_capture(app: tauri::AppHandle, path: String) -> AppResult<String> {
    let settings = crate::settings::load(&app)?;

    let dir = std::path::PathBuf::from(&settings.save_dir);
    std::fs::create_dir_all(&dir)?;

    let image = image::open(&path)
        .map_err(|e| AppError::Message(format!("Lecture de la capture impossible : {e}")))?;

    let name = crate::storage::naming::file_name(
        &crate::storage::naming::timestamp(),
        crate::storage::extension(settings.format),
    );
    let dest = dir.join(name);

    crate::storage::encode(&image, &dest, settings.format)?;
    Ok(dest.to_string_lossy().into_owned())
}
```

> `std::fs::copy` disparaît : on ne copie plus le PNG tel quel, on **encode**.

- [ ] **Step 6 : Déclarer le module `storage`**

Dans `src-tauri/src/lib.rs`, après `mod settings;` :

```rust
mod settings;
mod storage;
```

- [ ] **Step 7 : Vérifier (PowerShell)**

```powershell
cd C:\dev\10_ScreenCapt\SceenCapt_app\src-tauri
cargo test
```

Attendu : `test result: ok. 10 passed` (3 `settings` + 4 `preview` + 2
`storage::naming` + 1 `storage`).

Au premier `cargo test` après l'ajout des features, Cargo télécharge `zune-jpeg`
et `image-webp` : c'est normal.

- [ ] **Step 8 : Vérifier le comportement (PowerShell)**

```powershell
cd C:\dev\10_ScreenCapt\SceenCapt_app
npm run tauri dev
```

1. Dans la fenêtre principale (écran de test du jalon C), cliquer **Changer le
   format** jusqu'à obtenir `jpeg`, puis capturer et **Enregistrer** depuis
   l'aperçu.
2. Ouvrir `…\Pictures\ScreenCapt\` : un fichier `ScreenCapt-AAAAMMJJ-HHMMSS.jpg`
   doit exister et s'ouvrir.
3. Répéter avec `webp` puis `png` : les noms portent la bonne extension et les
   images s'ouvrent.

- [ ] **Step 9 : Commit**

```bash
git add src-tauri/src/storage/mod.rs src-tauri/src/storage/naming.rs \
        src-tauri/src/error.rs src-tauri/Cargo.toml src-tauri/Cargo.lock \
        src-tauri/src/commands.rs src-tauri/src/lib.rs
git -c user.name="DjoAHP" -c user.email="djo@local" \
  commit -m "feat(sp1-E1): enregistrement au format choisi + nom de fichier lisible"
```

---

## Task E2 — Commande `list_recent_captures`

Alimente le bloc « Captures récentes » de l'Accueil (E4) **sans** attendre le
jalon H : on lit simplement `settings.save_dir`.

**Files :**
- Create: `src-tauri/src/storage/recent.rs`
- Modify: `src-tauri/src/storage/mod.rs`
- Modify: `src-tauri/src/commands.rs`
- Modify: `src-tauri/src/lib.rs`
- Modify: `src/lib/tauri.ts`

- [ ] **Step 1 : Écrire le lecteur de dossier avec ses tests**

Créer `src-tauri/src/storage/recent.rs` :

```rust
//! Lecture des captures récentes d'un dossier (jalon E2).
//!
//! Objectif : alimenter la grille « Captures récentes » de l'Accueil. On se
//! contente de **lister le dossier d'enregistrement** : pas de base de données
//! tant que le jalon H ne l'exige pas.

use std::path::Path;
use std::time::UNIX_EPOCH;

use serde::Serialize;

use crate::error::{AppError, AppResult};

/// Extensions reconnues (ce que l'application sait produire).
const EXTENSIONS: [&str; 4] = ["png", "jpg", "jpeg", "webp"];

/// Métadonnées d'une capture déjà enregistrée sur le disque.
///
/// Miroir côté TypeScript : `CaptureFile` dans `src/lib/tauri.ts`.
#[derive(Debug, Clone, Serialize)]
pub struct CaptureFile {
    /// Chemin absolu du fichier.
    pub path: String,
    /// Nom du fichier seul (ex. `ScreenCapt-20261201-183045.png`).
    pub name: String,
    /// Largeur en pixels (`0` si les dimensions sont illisibles).
    pub width: u32,
    /// Hauteur en pixels (`0` si les dimensions sont illisibles).
    pub height: u32,
    /// Taille du fichier en octets.
    pub size: u64,
    /// Date de dernière modification (ms depuis l'epoch Unix).
    pub modified_ms: u64,
}

/// Liste les captures de `dir`, de la plus récente à la plus ancienne.
pub fn list(dir: &Path, limit: usize) -> AppResult<Vec<CaptureFile>> {
    let entries = match std::fs::read_dir(dir) {
        Ok(entries) => entries,
        // Dossier absent (premier lancement) : ce n'est pas une erreur.
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(AppError::Io(e)),
    };

    let mut files: Vec<CaptureFile> = entries
        .filter_map(|entry| entry.ok())
        .filter_map(|entry| describe(&entry.path()))
        .collect();

    files.sort_by(|a, b| b.modified_ms.cmp(&a.modified_ms));
    files.truncate(limit);
    Ok(files)
}

/// Décrit un fichier s'il s'agit d'une capture reconnue, sinon `None`.
fn describe(path: &Path) -> Option<CaptureFile> {
    let extension = path.extension()?.to_str()?.to_ascii_lowercase();
    if !EXTENSIONS.contains(&extension.as_str()) {
        return None;
    }

    let metadata = std::fs::metadata(path).ok()?;
    if !metadata.is_file() {
        return None;
    }

    // `image_dimensions` ne lit que l'en-tête : peu coûteux, même sur des
    // dizaines de fichiers. En cas d'échec (fichier corrompu), on renvoie 0 × 0
    // plutôt que d'échouer : une vignette vaut mieux qu'une erreur globale.
    let (width, height) = image::image_dimensions(path).unwrap_or((0, 0));

    let modified_ms = metadata
        .modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0);

    Some(CaptureFile {
        path: path.to_string_lossy().into_owned(),
        name: path.file_name()?.to_string_lossy().into_owned(),
        width,
        height,
        size: metadata.len(),
        modified_ms,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Dossier temporaire unique au processus et au test.
    fn temp_dir(tag: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "screencapt-test-{tag}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// Écrit un vrai PNG minuscule (l'encodage PNG est déjà une dépendance).
    fn write_png(path: &Path, width: u32, height: u32) {
        let pixels = image::RgbaImage::from_pixel(width, height, image::Rgba([10, 20, 30, 255]));
        pixels.save(path).unwrap();
    }

    #[test]
    fn lists_only_images_and_reads_their_dimensions() {
        let dir = temp_dir("recent");
        write_png(&dir.join("ScreenCapt-a.png"), 4, 3);
        std::fs::write(dir.join("notes.txt"), b"pas une image").unwrap();

        let files = list(&dir, 10).unwrap();

        assert_eq!(files.len(), 1, "seules les captures doivent être listées");
        assert_eq!(files[0].name, "ScreenCapt-a.png");
        assert_eq!(files[0].width, 4);
        assert_eq!(files[0].height, 3);
        assert_eq!(files[0].size, std::fs::metadata(dir.join("ScreenCapt-a.png")).unwrap().len());

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_missing_directory_yields_an_empty_list() {
        let dir = std::env::temp_dir().join("screencapt-test-absent-xyz");
        let _ = std::fs::remove_dir_all(&dir);

        assert!(list(&dir, 5).unwrap().is_empty());
    }
}
```

- [ ] **Step 2 : Déclarer le sous-module**

Dans `src-tauri/src/storage/mod.rs`, sous `pub mod naming;` :

```rust
pub mod naming;
pub mod recent;
```

- [ ] **Step 3 : Ajouter la commande**

Dans `src-tauri/src/commands.rs`, **après** `save_capture` :

```rust
/// Liste les captures récentes du dossier configuré (Accueil, jalon E2).
#[tauri::command]
pub fn list_recent_captures(
    app: tauri::AppHandle,
    limit: usize,
) -> AppResult<Vec<crate::storage::recent::CaptureFile>> {
    let settings = crate::settings::load(&app)?;
    crate::storage::recent::list(std::path::Path::new(&settings.save_dir), limit)
}
```

- [ ] **Step 4 : Enregistrer la commande**

Dans `src-tauri/src/lib.rs`, `invoke_handler`, après `commands::save_capture,` :

```rust
            commands::save_capture,
            commands::list_recent_captures,
```

- [ ] **Step 5 : Exposer au front**

Dans `src/lib/tauri.ts`, après `saveCapture` :

```ts
/** Métadonnées d'une capture déjà enregistrée (miroir de `CaptureFile`). */
export interface CaptureFile {
  path: string;
  name: string;
  width: number;
  height: number;
  size: number;
  modified_ms: number;
}

/** Liste les captures récentes du dossier configuré. */
export function listRecentCaptures(limit = 12): Promise<CaptureFile[]> {
  return invoke<CaptureFile[]>("list_recent_captures", { limit });
}
```

- [ ] **Step 6 : Vérifier (PowerShell)**

```powershell
cd C:\dev\10_ScreenCapt\SceenCapt_app
npx tsc --noEmit
cd src-tauri
cargo test
```

Attendu : `tsc` silencieux ; `test result: ok. 12 passed` (les 10 de E1 + 2
`storage::recent`).

- [ ] **Step 7 : Commit**

```bash
git add src-tauri/src/storage/recent.rs src-tauri/src/storage/mod.rs \
        src-tauri/src/commands.rs src-tauri/src/lib.rs src/lib/tauri.ts
git -c user.name="DjoAHP" -c user.email="djo@local" \
  commit -m "feat(sp1-E2): commande list_recent_captures (scan du dossier)"
```

---

## Task E3 — Coquille de la fenêtre principale (sidebar + routage d'onglets)

On remplace l'écran de test du jalon C (`src/App.tsx`) par une **vraie coquille** :
barre latérale de navigation + zone de contenu qui change de vue. Aucune donnée
backend dans cette tâche : les vues sont des squelettes, remplies en E4/E5/E6.

**Files :**
- Create: `src/components/Sidebar.tsx`
- Create: `src/windows/MainWindow.tsx`
- Create: `src/views/HomeView.tsx` (squelette)
- Create: `src/views/PreferencesView.tsx` (squelette)
- Create: `src/views/LibraryView.tsx` (squelette)
- Modify: `src/main.tsx`
- Delete: `src/App.tsx`

- [ ] **Step 1 : Créer la barre latérale**

Créer `src/components/Sidebar.tsx` :

```tsx
// Barre latérale : navigation entre les espaces de la fenêtre principale.
import type { ReactNode } from "react";

/** Onglets disponibles dans la fenêtre principale. */
export type Tab = "home" | "library" | "preferences";

interface SidebarProps {
  active: Tab;
  onChange: (tab: Tab) => void;
}

/** Un élément de navigation : libellé + icône SVG en trait. */
const ITEMS: { id: Tab; label: string; icon: ReactNode }[] = [
  {
    id: "home",
    label: "Accueil",
    icon: (
      <svg viewBox="0 0 24 24" className="h-4 w-4" fill="none" stroke="currentColor" strokeWidth={1.6}>
        <path d="M3 11l9-8 9 8" />
        <path d="M5 10v10h14V10" />
      </svg>
    ),
  },
  {
    id: "library",
    label: "Bibliothèque",
    icon: (
      <svg viewBox="0 0 24 24" className="h-4 w-4" fill="none" stroke="currentColor" strokeWidth={1.6}>
        <rect x="3" y="4" width="18" height="16" rx="2" />
        <path d="M3 9h18" />
      </svg>
    ),
  },
  {
    id: "preferences",
    label: "Préférences",
    icon: (
      <svg viewBox="0 0 24 24" className="h-4 w-4" fill="none" stroke="currentColor" strokeWidth={1.6}>
        <circle cx="12" cy="12" r="3" />
        <path d="M12 3v3M12 18v3M3 12h3M18 12h3" />
      </svg>
    ),
  },
];

export default function Sidebar({ active, onChange }: SidebarProps) {
  return (
    <aside className="flex w-[210px] shrink-0 flex-col gap-1.5 border-r border-white/10 bg-white/[0.03] px-3 py-4">
      <div className="flex items-center gap-2 px-2 pb-3 text-sm font-bold">
        <img src="/logo.svg" alt="" className="h-5 w-5" />
        Screen<span className="-ml-2 text-accent">Capt</span>
      </div>

      {ITEMS.map((item) => {
        const isActive = item.id === active;
        return (
          <button
            key={item.id}
            type="button"
            onClick={() => onChange(item.id)}
            className={`flex items-center gap-2.5 rounded-[10px] px-3 py-2 text-left text-[12.5px] transition ${
              isActive
                ? "border border-accent/30 bg-accent/15 text-white"
                : "border border-transparent text-muted hover:bg-white/5 hover:text-ink"
            }`}
          >
            {item.icon}
            {item.label}
          </button>
        );
      })}

      <span className="mt-auto px-2 text-[10px] text-muted/60">v0.1 · SP1</span>
    </aside>
  );
}
```

- [ ] **Step 2 : Créer les trois vues squelettes**

Créer `src/views/HomeView.tsx` :

```tsx
// Accueil : capture rapide + captures récentes (rempli en E4).
export default function HomeView() {
  return <div>Accueil — à venir (E4)</div>;
}
```

Créer `src/views/PreferencesView.tsx` :

```tsx
// Préférences : dossier, format, raccourcis (rempli en E5).
export default function PreferencesView() {
  return <div>Préférences — à venir (E5)</div>;
}
```

Créer `src/views/LibraryView.tsx` :

```tsx
// Bibliothèque : historique complet (jalon SP3).
export default function LibraryView() {
  return <div>Bibliothèque — à venir (SP3)</div>;
}
```

- [ ] **Step 3 : Créer la coquille `MainWindow`**

Créer `src/windows/MainWindow.tsx` :

```tsx
// Fenêtre principale de ScreenCapt : barre latérale + vue active.
import { useState } from "react";
import Sidebar, { type Tab } from "../components/Sidebar";
import HomeView from "../views/HomeView";
import LibraryView from "../views/LibraryView";
import PreferencesView from "../views/PreferencesView";

export default function MainWindow() {
  const [tab, setTab] = useState<Tab>("home");

  return (
    <div className="flex h-full bg-canvas text-ink">
      <Sidebar active={tab} onChange={setTab} />
      <main className="min-w-0 flex-1 overflow-y-auto p-6">
        {tab === "home" && <HomeView />}
        {tab === "library" && <LibraryView />}
        {tab === "preferences" && <PreferencesView />}
      </main>
    </div>
  );
}
```

- [ ] **Step 4 : Router `main` vers `MainWindow`**

Remplacer le contenu de `src/main.tsx` par :

```tsx
import React from "react";
import ReactDOM from "react-dom/client";
import { getCurrentWindow } from "@tauri-apps/api/window";
import MainWindow from "./windows/MainWindow";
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
    {label === "preview" ? <PreviewWindow /> : <MainWindow />}
  </React.StrictMode>,
);
```

- [ ] **Step 5 : Supprimer l'ancien écran de test**

```bash
git rm src/App.tsx
```

- [ ] **Step 6 : Vérifier (PowerShell)**

```powershell
cd C:\dev\10_ScreenCapt\SceenCapt_app
npx tsc --noEmit
```

Attendu : aucune erreur. `App.tsx` supprimé ne doit plus être référencé.

Puis visualiser :

```powershell
npm run tauri dev
```

La fenêtre principale affiche la sidebar (Accueil actif) et une zone de contenu ;
cliquer sur **Bibliothèque** puis **Préférences** change le texte affiché.

- [ ] **Step 7 : Commit**

```bash
git add src/components/Sidebar.tsx src/windows/MainWindow.tsx \
        src/views/HomeView.tsx src/views/PreferencesView.tsx src/views/LibraryView.tsx \
        src/main.tsx
git -c user.name="DjoAHP" -c user.email="djo@local" \
  commit -m "feat(sp1-E3): coquille de la fenêtre principale (sidebar + onglets)"
```

---

## Task E4 — `HomeView` : capture rapide + captures récentes

On remplit l'Accueil : trois cartes de capture (seule **Écran** est active en
SP1 ; Fenêtre et Zone arrivent aux jalons F/G) et la grille des captures
récentes alimentée par `list_recent_captures` (E2).

**Files :**
- Modify: `src/views/HomeView.tsx`

- [ ] **Step 1 : Écrire la vue**

Remplacer `src/views/HomeView.tsx` par :

```tsx
// Accueil : capture rapide (Écran en SP1) + grille des captures récentes.
import { useCallback, useEffect, useState } from "react";
import { convertFileSrc } from "@tauri-apps/api/core";
import { revealItemInDir } from "@tauri-apps/plugin-opener";
import {
  captureScreen,
  getSettings,
  listRecentCaptures,
  type CaptureFile,
  type Settings,
} from "../lib/tauri";

/** Taille lisible (Ko / Mo) pour le pied de vignette. */
function formatSize(bytes: number): string {
  if (bytes < 1024) return `${bytes} o`;
  if (bytes < 1024 * 1024) return `${Math.round(bytes / 1024)} Ko`;
  return `${(bytes / (1024 * 1024)).toFixed(1)} Mo`;
}

/** Extension en majuscules pour l'étiquette de vignette. */
function extension(name: string): string {
  const dot = name.lastIndexOf(".");
  return dot >= 0 ? name.slice(dot + 1).toUpperCase() : "";
}

export default function HomeView() {
  const [settings, setSettings] = useState<Settings | null>(null);
  const [files, setFiles] = useState<CaptureFile[]>([]);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");

  const refresh = useCallback(async () => {
    try {
      setFiles(await listRecentCaptures(12));
      setError("");
    } catch (e) {
      setError(String(e));
    }
  }, []);

  useEffect(() => {
    getSettings().then(setSettings).catch((e) => setError(String(e)));
    refresh();
  }, [refresh]);

  async function quickCapture() {
    setBusy(true);
    try {
      // Déclenche la capture + l'aperçu flottant ; l'enregistrement se fait
      // ensuite depuis l'aperçu (bouton Enregistrer).
      await captureScreen();
      setError("");
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  }

  const shortcuts = settings?.hotkeys;

  return (
    <div className="mx-auto max-w-5xl">
      <h1 className="text-xl font-bold">Accueil</h1>
      <p className="mt-0.5 text-[12px] text-muted">
        Capture rapide et dernières captures
      </p>

      {/* Cartes de capture. Seule l'Écran fonctionne en SP1. */}
      <div className="mt-5 grid gap-3 sm:grid-cols-3">
        <button
          type="button"
          disabled
          className="cursor-not-allowed rounded-[14px] border border-white/10 bg-white/5 p-3.5 text-left opacity-50"
        >
          <span className="block text-[13px] font-semibold">Zone</span>
          <span className="text-[11px] text-muted">{shortcuts?.region ?? "—"} · bientôt</span>
        </button>

        <button
          type="button"
          disabled
          className="cursor-not-allowed rounded-[14px] border border-white/10 bg-white/5 p-3.5 text-left opacity-50"
        >
          <span className="block text-[13px] font-semibold">Fenêtre</span>
          <span className="text-[11px] text-muted">{shortcuts?.window ?? "—"} · bientôt</span>
        </button>

        <button
          type="button"
          onClick={quickCapture}
          disabled={busy}
          className="rounded-[14px] border border-white/12 bg-white/5 p-3.5 text-left transition hover:border-accent/50 hover:bg-accent/10 active:scale-[0.99] disabled:opacity-60"
        >
          <span className="block text-[13px] font-semibold">Écran</span>
          <span className="text-[11px] text-muted">
            {shortcuts?.screen ?? "—"}
            {busy ? " · capture…" : ""}
          </span>
        </button>
      </div>

      <div className="mt-6 flex items-center justify-between">
        <h2 className="text-[11px] font-semibold uppercase tracking-wider text-muted">
          Captures récentes
        </h2>
        <button
          type="button"
          onClick={refresh}
          className="rounded-lg border border-white/12 bg-white/5 px-3 py-1 text-[12px] transition hover:bg-white/10"
        >
          Rafraîchir
        </button>
      </div>

      {files.length === 0 ? (
        <p className="mt-4 rounded-[12px] border border-dashed border-white/12 p-6 text-center text-[12px] text-muted">
          Aucune capture pour l'instant. Utilise la carte « Écran » ci-dessus.
        </p>
      ) : (
        <div className="mt-3 grid grid-cols-2 gap-3 sm:grid-cols-4">
          {files.map((file) => (
            <button
              key={file.path}
              type="button"
              title={`Ouvrir l'emplacement de ${file.name}`}
              onClick={() => revealItemInDir(file.path).catch((e) => setError(String(e)))}
              className="overflow-hidden rounded-[11px] border border-white/10 bg-white/[0.04] text-left transition hover:border-accent/40"
            >
              <img
                src={convertFileSrc(file.path)}
                alt={file.name}
                className="h-20 w-full object-cover"
              />
              <span className="block px-2 py-1.5 text-[10px] text-muted">
                {file.width}×{file.height} · {formatSize(file.size)} · {extension(file.name)}
              </span>
            </button>
          ))}
        </div>
      )}

      {error && <p className="mt-4 text-[12px] text-danger">Erreur : {error}</p>}
    </div>
  );
}
```

> **Pourquoi `revealItemInDir` ?** Elle est déjà couverte par `opener:default`
> (aucune permission à ajouter) et ouvre l'Explorateur sur le fichier — plus
> utile, pour l'instant, qu'un aperçu plein écran.

- [ ] **Step 2 : Vérifier (PowerShell)**

```powershell
cd C:\dev\10_ScreenCapt\SceenCapt_app
npx tsc --noEmit
npm run tauri dev
```

1. Accueil : les trois cartes s'affichent, Écran est cliquable.
2. Cliquer **Écran** → l'aperçu apparaît ; **Enregistrer**.
3. Revenir sur la fenêtre principale, cliquer **Rafraîchir** : la vignette
   apparaît. Cliquer la vignette ouvre l'Explorateur sur le fichier.

- [ ] **Step 3 : Commit**

```bash
git add src/views/HomeView.tsx
git -c user.name="DjoAHP" -c user.email="djo@local" \
  commit -m "feat(sp1-E4): Accueil — capture rapide et captures récentes"
```

---

## Task E5 — Préférences + application à chaud (dossier, format, raccourci)

Dernière brique fonctionnelle : rendre `set_settings` **actif**. Aujourd'hui il ne
fait qu'écrire le fichier ; après cette tâche il **autorise aussi le dossier**
pour le protocole `asset://` et **réenregistre le raccourci** de capture d'écran.

**Files :**
- Modify: `src-tauri/src/hotkeys.rs`
- Modify: `src-tauri/src/commands.rs`
- Modify: `src-tauri/src/lib.rs`
- Modify: `src/views/PreferencesView.tsx`

- [ ] **Step 1 : Généraliser `hotkeys` en `apply`**

Remplacer `src-tauri/src/hotkeys.rs` par :

```rust
//! Raccourcis clavier globaux (jalon D, étendu en E5).
//!
//! Un seul raccourci est actif : la capture d'écran (`settings.hotkeys.screen`).
//! Les raccourcis fenêtre et zone seront branchés aux jalons F et G.
//!
//! L'enregistrement se fait **côté Rust** : aucune capability JS n'est requise,
//! et le raccourci est actif même quand ScreenCapt est en arrière-plan.

use std::sync::Mutex;

use tauri::{App, AppHandle, Manager};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};

use crate::settings::Settings;

/// Raccourci actuellement enregistré (évite un doublon à l'enregistrement).
#[derive(Default)]
pub struct ActiveHotkey(Mutex<Option<String>>);

/// Enregistre le raccourci de capture d'écran au démarrage.
pub fn init(app: &App) -> tauri::Result<()> {
    app.manage(ActiveHotkey::default());
    let accelerator = Settings::load_or_default(app.app_handle()).hotkeys.screen;
    apply(app.app_handle(), &accelerator);
    Ok(())
}

/// (Ré)enregistre le raccourci de capture d'écran.
///
/// Idempotent : si l'accélérateur est déjà actif, on ne fait rien (l'API refuse
/// d'enregistrer deux fois le même raccourci). Sinon on retire l'ancien avant
/// d'installer le nouveau, pour ne jamais laisser deux raccourcis actifs.
pub fn apply(app: &AppHandle, accelerator: &str) {
    let state = app.state::<ActiveHotkey>();
    let mut current = state.0.lock().expect("verrou du raccourci empoisonné");

    if current.as_deref() == Some(accelerator) {
        return;
    }

    let manager = app.global_shortcut();
    if let Some(old) = current.take() {
        if let Err(e) = manager.unregister(old.as_str()) {
            eprintln!("Ancien raccourci « {old} » non retiré : {e}");
        }
    }

    // Le closure est **inline** dans `on_shortcut` : c'est ce qui permet à Rust
    // d'inférer le type de `event` (un `let handler = |...|` perd ce contexte).
    // Un raccourci déjà pris par une autre application ne doit pas bloquer :
    // on journalise et on continue (le réglage reste enregistré côté store).
    match manager.on_shortcut(accelerator, move |app, _shortcut, event| {
        // Déclenchement à l'**appui** uniquement (évite le doublon relâchement).
        if event.state == ShortcutState::Pressed {
            if let Err(e) = crate::commands::capture_screen_and_show(app) {
                eprintln!("Capture via raccourci impossible : {e}");
            }
        }
    }) {
        Ok(()) => *current = Some(accelerator.to_string()),
        Err(e) => eprintln!("Raccourci « {accelerator} » non enregistré : {e}"),
    }
}
```

> **Pourquoi un `Mutex` dans un state Tauri ?** `on_shortcut`/`unregister`
> modifient un registre global : il faut savoir quel accélérateur est actif pour
> retirer le bon. Le state Tauri (`app.manage`) évite une variable `static mut`
> et reste accessible depuis les commandes.

- [ ] **Step 2 : Rendre `set_settings` actif**

Dans `src-tauri/src/commands.rs`, remplacer `set_settings` par :

```rust
/// Persiste les réglages, puis **applique** ce qui doit l'être tout de suite :
/// le dossier pour le protocole `asset://` et le raccourci de capture d'écran.
#[tauri::command]
pub fn set_settings(
    app: tauri::AppHandle,
    settings: crate::settings::Settings,
) -> AppResult<()> {
    crate::settings::save(&app, &settings)?;

    // Les vignettes de l'Accueil sont chargées via `convertFileSrc`, donc
    // `asset://`. Le scope statique de `tauri.conf.json` ne couvre que
    // `$PICTURE`/`$TEMP` : un dossier personnalisé doit être autorisé ici.
    app.asset_protocol_scope()
        .allow_directory(&settings.save_dir, true)
        .map_err(|e| AppError::Message(format!("Dossier non autorisé : {e}")))?;

    // Applique le raccourci à chaud (pas besoin de relancer l'application).
    crate::hotkeys::apply(&app, &settings.hotkeys.screen);

    Ok(())
}
```

- [ ] **Step 3 : Autoriser le dossier au démarrage**

Dans `src-tauri/src/lib.rs`, dans `setup`, **juste avant** `crate::hotkeys::init(app)?;` :

```rust
            // Autorise dès le démarrage le dossier d'enregistrement configuré,
            // pour que les vignettes (protocole `asset://`) s'affichent même si
            // l'utilisateur a choisi un dossier hors `$PICTURE` lors d'une
            // session précédente.
            let settings = crate::settings::Settings::load_or_default(app.handle());
            let _ = app
                .asset_protocol_scope()
                .allow_directory(&settings.save_dir, true);

            // Raccourcis globaux (jalon D4).
            crate::hotkeys::init(app)?;
```

- [ ] **Step 4 : Écrire la vue Préférences**

Remplacer `src/views/PreferencesView.tsx` par :

```tsx
// Préférences : dossier d'enregistrement, format d'export, raccourcis.
import { useEffect, useState, type ReactNode } from "react";
import {
  getSettings,
  setSettings,
  type ExportFormat,
  type Settings,
} from "../lib/tauri";

const FORMATS: ExportFormat[] = ["png", "jpeg", "webp"];

/** Libellé + champ d'une ligne de réglage. */
function Field({ label, hint, children }: {
  label: string;
  hint?: string;
  children: ReactNode;
}) {
  return (
    <label className="block">
      <span className="text-[12px] font-semibold">{label}</span>
      {hint && <span className="ml-2 text-[11px] text-muted">{hint}</span>}
      <span className="mt-1.5 block">{children}</span>
    </label>
  );
}

const inputClass =
  "w-full rounded-[10px] border border-white/12 bg-elevated px-3 py-2 text-[13px] outline-none transition focus:border-accent/60";

export default function PreferencesView() {
  const [draft, setDraft] = useState<Settings | null>(null);
  const [status, setStatus] = useState("");
  const [error, setError] = useState("");

  useEffect(() => {
    getSettings()
      .then((s) => {
        setDraft(s);
        setError("");
      })
      .catch((e) => setError(String(e)));
  }, []);

  if (!draft) {
    return (
      <div className="mx-auto max-w-2xl">
        <h1 className="text-xl font-bold">Préférences</h1>
        <p className="mt-3 text-[12px] text-muted">
          {error ? `Erreur : ${error}` : "Chargement…"}
        </p>
      </div>
    );
  }

  function patch(values: Partial<Settings>) {
    setDraft((d) => (d ? { ...d, ...values } : d));
  }

  function patchHotkey(key: keyof Settings["hotkeys"], value: string) {
    setDraft((d) => (d ? { ...d, hotkeys: { ...d.hotkeys, [key]: value } } : d));
  }

  async function save() {
    // `draft` est déjà non-null ici (retour anticipé plus haut) : on le copie
    // dans une locale pour ne pas dépendre du rétrécissement de type dans une
    // fonction imbriquée.
    const current = draft;
    if (!current) return;
    try {
      await setSettings(current);
      setStatus("Réglages enregistrés.");
      setError("");
    } catch (e) {
      setStatus("");
      setError(String(e));
    }
  }

  return (
    <div className="mx-auto max-w-2xl">
      <h1 className="text-xl font-bold">Préférences</h1>
      <p className="mt-0.5 text-[12px] text-muted">
        Enregistrement et raccourcis
      </p>

      <div className="mt-5 space-y-4 rounded-[14px] border border-white/10 bg-white/[0.03] p-5">
        <Field label="Dossier d'enregistrement" hint="chemin complet">
          <input
            className={inputClass}
            value={draft.save_dir}
            onChange={(e) => patch({ save_dir: e.target.value })}
            spellCheck={false}
          />
        </Field>

        <Field label="Format d'export">
          <select
            className={inputClass}
            value={draft.format}
            onChange={(e) => patch({ format: e.target.value as ExportFormat })}
          >
            {FORMATS.map((f) => (
              <option key={f} value={f}>
                {f.toUpperCase()}
              </option>
            ))}
          </select>
        </Field>

        <Field label="Raccourci — Écran" hint="appliqué immédiatement">
          <input
            className={inputClass}
            value={draft.hotkeys.screen}
            onChange={(e) => patchHotkey("screen", e.target.value)}
            spellCheck={false}
          />
        </Field>

        <Field label="Raccourci — Fenêtre" hint="actif au jalon F">
          <input
            className={inputClass}
            value={draft.hotkeys.window}
            onChange={(e) => patchHotkey("window", e.target.value)}
            spellCheck={false}
          />
        </Field>

        <Field label="Raccourci — Zone" hint="actif au jalon G">
          <input
            className={inputClass}
            value={draft.hotkeys.region}
            onChange={(e) => patchHotkey("region", e.target.value)}
            spellCheck={false}
          />
        </Field>
      </div>

      <div className="mt-4 flex items-center gap-3">
        <button
          type="button"
          onClick={save}
          className="rounded-[10px] bg-accent px-4 py-2 text-[13px] font-semibold text-canvas transition hover:brightness-110 active:scale-[0.98]"
        >
          Enregistrer
        </button>
        {status && <span className="text-[12px] text-success">{status}</span>}
        {error && <span className="text-[12px] text-danger">Erreur : {error}</span>}
      </div>

      <p className="mt-4 text-[11px] text-muted">
        Les raccourcis utilisent la syntaxe des « accélérateurs » (ex.
        <code className="mx-1 rounded bg-white/10 px-1">Ctrl+Shift+1</code>).
      </p>
    </div>
  );
}
```

- [ ] **Step 5 : Vérifier (PowerShell)**

```powershell
cd C:\dev\10_ScreenCapt\SceenCapt_app
npx tsc --noEmit
cd src-tauri
cargo test
```

Attendu : `tsc` silencieux ; `cargo test` toujours vert (12 tests, aucun test
n'est impacté par E5).

Puis, en `npm run tauri dev` :

1. Préférences → changer le dossier (ex. `C:\demos\captures`), le format
   (`jpeg`), le raccourci Écran (`Ctrl+Alt+1`), puis **Enregistrer**.
2. Capturer avec le **nouveau** raccourci : l'aperçu apparaît. Enregistrer.
3. Accueil → **Rafraîchir** : la vignette s'affiche (le scope `asset://` a bien
   été étendu au nouveau dossier) et le fichier est un `.jpg` dans `C:\demos\captures`.

- [ ] **Step 6 : Commit**

```bash
git add src-tauri/src/hotkeys.rs src-tauri/src/commands.rs src-tauri/src/lib.rs \
        src/views/PreferencesView.tsx
git -c user.name="DjoAHP" -c user.email="djo@local" \
  commit -m "feat(sp1-E5): Préférences — dossier, format et raccourci appliqués à chaud"
```

---

## Task E6 — `LibraryView` (placeholder) + finitions

La Bibliothèque complète (recherche, favoris, filtres) est le jalon **SP3**.
Ici on pose un état vide honnête, on aligne l'icône de fenêtre et on vérifie
l'ensemble du jalon.

**Files :**
- Modify: `src/views/LibraryView.tsx`
- Modify: `docs/superpowers/plans/2026-11-30-screencapt-sp1-roadmap.md`

- [ ] **Step 1 : Écrire le placeholder de la Bibliothèque**

Remplacer `src/views/LibraryView.tsx` par :

```tsx
// Bibliothèque : historique complet des captures (jalon SP3).
export default function LibraryView() {
  return (
    <div className="mx-auto max-w-2xl">
      <h1 className="text-xl font-bold">Bibliothèque</h1>
      <p className="mt-0.5 text-[12px] text-muted">
        Historique, recherche et favoris
      </p>

      <div className="mt-6 flex flex-col items-center gap-3 rounded-[14px] border border-dashed border-white/12 bg-white/[0.02] p-10 text-center">
        <svg
          viewBox="0 0 24 24"
          className="h-9 w-9 text-muted"
          fill="none"
          stroke="currentColor"
          strokeWidth={1.4}
        >
          <rect x="3" y="4" width="18" height="16" rx="2" />
          <path d="M3 9h18" />
        </svg>
        <p className="text-[13px] font-semibold">Bientôt disponible</p>
        <p className="max-w-sm text-[12px] text-muted">
          La bibliothèque complète (recherche, favoris, filtres) arrive dans un
          prochain jalon. En attendant, retrouve tes captures récentes sur
          l'Accueil ou dans ton dossier d'enregistrement.
        </p>
      </div>
    </div>
  );
}
```

- [ ] **Step 2 : Cocher le jalon E dans la roadmap**

Dans `docs/superpowers/plans/2026-11-30-screencapt-sp1-roadmap.md`, à la section
du **jalon E**, marquer les sous-parties comme faites (ajouter `✅` devant
**E1**, **E2**, **E3** ou transformer les lignes en « — fait (jalon E) »), et
ajouter une ligne de statut : `Jalon E — terminé le 2026-12-01`.

> Adapter la mise en forme à ce qui est déjà utilisé dans la roadmap pour rester
> cohérent (le fichier est lu par un humain, pas par un script).

- [ ] **Step 3 : Vérification finale (PowerShell)**

```powershell
cd C:\dev\10_ScreenCapt\SceenCapt_app
npx tsc --noEmit
cd src-tauri
cargo test
cd ..
npm run build
```

Attendu : `tsc` silencieux, `cargo test` → **12 passed**, `npm run build` OK
(type-check + build Vite).

Dernier contrôle manuel en `npm run tauri dev` : Accueil / Bibliothèque /
Préférences s'enchaînent sans erreur console, et la capture Écran → Enregistrer →
Rafraîchir fonctionne de bout en bout.

- [ ] **Step 4 : Commit**

```bash
git add src/views/LibraryView.tsx \
        docs/superpowers/plans/2026-11-30-screencapt-sp1-roadmap.md
git -c user.name="DjoAHP" -c user.email="djo@local" \
  commit -m "feat(sp1-E6): placeholder Bibliothèque + roadmap à jour"
```

---

## Fin de jalon — Pull Request `feat/sp1-jalon-e` → `main`

Une fois E1 → E6 fusionnés localement et vérifiés sous Windows :

- [ ] Pousser la branche et ouvrir la PR :

```bash
git push -u origin feat/sp1-jalon-e
gh pr create --repo DjoAHP/ScreenCapt \
  --base main --head feat/sp1-jalon-e \
  --title "SP1 — Jalon E : enregistrement & réglages UI" \
  --body "## Jalon E

- **E1** — enregistrement au format choisi (PNG/JPEG/WebP) + nom
  \`ScreenCapt-AAAAMMJJ-HHMMSS.<ext>\` (heure locale via \`GetLocalTime\`).
- **E2** — commande \`list_recent_captures\` (scan de \`save_dir\`).
- **E3** — coquille de la fenêtre principale (sidebar + onglets).
- **E4** — Accueil : capture rapide + captures récentes.
- **E5** — Préférences : dossier / format / raccourci appliqués à chaud
  (scope \`asset://\` + \`hotkeys::apply\`).
- **E6** — placeholder Bibliothèque + roadmap à jour.

### Vérifications
- \`cargo test\` → 12 passed
- \`npx tsc --noEmit\` → OK
- \`npm run build\` → OK
- Parcours manuel : capture Écran → Enregistrer → Rafraîchir → vignette.

### Hors périmètre
Capture fenêtre (F) et zone (G), éditeur SP2, bibliothèque SQLite (H), barre
flottante des modes."
```

- [ ] Attendre la revue / l'accord de l'utilisateur, puis **fusionner en merge
  commit** et **supprimer la branche** :

```bash
gh pr merge --merge --delete-branch
git checkout main && git pull
```

---

## Auto-revue du plan

- [ ] **Couverture de la spec** — E1 (format + nommage), E2 (liste récente), E3
  (coquille), E4 (Accueil), E5 (Préférences + application à chaud), E6
  (placeholder + roadmap) : les trois sous-parties de la roadmap E sont traitées.
- [ ] **Aucun placeholder** — chaque étape contient le code ou la commande
  exacts ; les seuls « à venir » sont des **textes d'UI** volontaires.
- [ ] **Cohérence des types** — `CaptureFile` Rust (E2) ↔ `CaptureFile` TS (E2) ;
  `list_recent_captures(limit)` ↔ `listRecentCaptures(limit)` ; `hotkeys::apply`
  (E5) remplace bien `init` sans laisser d'appel orphelin dans `lib.rs`.
- [ ] **Ordre des tâches** — E1 fournit `storage::naming`/`encode` utilisés par
  `save_capture` ; E2 ajoute `recent` ; E4 consomme `list_recent_captures` ; E5
  applique les réglages dont dépendent E4 (scope) — l'ordre est respecté.
- [ ] **Risque `allow_directory`** — signalé explicitement (E5) car sans lui les
  vignettes d'un dossier personnalisé resteraient blanches.
