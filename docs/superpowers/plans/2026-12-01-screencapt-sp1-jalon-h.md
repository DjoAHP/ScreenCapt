# Jalon H — Bibliothèque (base SQLite) — Plan d'implémentation

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development
> (recommandé) ou superpowers:executing-plans pour exécuter ce plan **tâche par
> tâche**.
>
> Ce document est le plan détaillé du **jalon H** de SP1. Implémenter **tâche par
> tâche**, en s'arrêtant pour vérification. Le code s'édite sous **WSL** ;
> `cargo`/`npm run build` se lancent sous **Windows (PowerShell)**. Le toolchain
> Windows reste toutefois invocable depuis WSL via
> `/mnt/c/Users/djodj/.cargo/bin/cargo.exe`.

**Goal :** indexer chaque capture **enregistrée** dans une base **SQLite**
(chemin, nom, dimensions, format, date) et livrer une commande
`list_captures(limit, offset, query)` pour la relire — socle de la fenêtre
Bibliothèque (SP3).

**Architecture :** un module `storage/db.rs` autonome expose `connect`,
`ensure_schema`, `insert` (cœur testable, sur une connexion quelconque), `record`
(ouverture + insertion, utilisé par le backend) et `list`. La connexion est
**ouverte à la demande** (aucun état partagé). L'insertion se fait **au mieux**
dans `save_capture` : une défaillance de la base ne remet **jamais** en cause
l'enregistrement du fichier. L'Accueil **ne change pas** (il lit toujours le
dossier) ; seule la commande `list_captures` est ajoutée.

**Tech Stack :** Rust (`rusqlite` avec SQLite **bundled**), Tauri 2, TypeScript.

**Hors périmètre (assumé) :** fenêtre Bibliothèque complète, recherche visuelle,
favoris, tags, suppression, « backfill » des fichiers existants, alimentation de
`source_app` (SP3+).

---

## Structure des fichiers

| Fichier | Rôle | Action |
|---|---|---|
| `src-tauri/Cargo.toml` | dépendance `rusqlite` (`bundled`) | Modifier |
| `src-tauri/src/error.rs` | `From<rusqlite::Error>` | Modifier |
| `src-tauri/src/storage/db.rs` | schéma + insertion + lecture (SQLite) | **Créer** |
| `src-tauri/src/storage/mod.rs` | exposer `pub mod db;` | Modifier |
| `src-tauri/src/storage/naming.rs` | `iso_timestamp()` + test | Modifier |
| `src-tauri/src/commands.rs` | insertion dans `save_capture` + commande `list_captures` | Modifier |
| `src-tauri/src/lib.rs` | enregistrer `list_captures` | Modifier |
| `src/lib/tauri.ts` | type `CaptureMeta` + wrapper `listCaptures` | Modifier |
| `docs/superpowers/plans/2026-11-30-screencapt-sp1-roadmap.md` | cocher le jalon H | Modifier |

> `tauri.conf.json`, `capabilities/default.json` et **tout composant React** ne
> changent pas : aucune nouvelle fenêtre, aucune nouvelle permission.

---

## Task H1 — Fondations : dépendance `rusqlite` + conversion d'erreur

**Files :**
- Modify: `src-tauri/Cargo.toml`
- Modify: `src-tauri/src/error.rs`

- [ ] **Step 1 : Ajouter la dépendance SQLite**

Dans `src-tauri/Cargo.toml`, sous `serde_json = "1"` (bloc `[dependencies]`),
ajouter :

```toml
# Base SQLite de la bibliothèque (jalon H). La feature `bundled` compile SQLite
# DANS le binaire : aucun `sqlite3.dll` à fournir sous Windows.
rusqlite = { version = "0.43", features = ["bundled"] }
```

> **Note de build :** la première compilation après cet ajout est plus longue
> (compilation du C de SQLite). Elle nécessite un compilateur C — **déjà requis**
> par Tauri (MSVC Build Tools).

- [ ] **Step 2 : Ajouter la conversion d'erreur**

Dans `src-tauri/src/error.rs`, après le bloc
`impl From<image::ImageError> for AppError { … }` (et avant le bloc
`impl serde::Serialize for AppError`), ajouter :

```rust
// Conversion automatique : permet d'utiliser `?` sur les opérations SQLite
// (module `storage::db`, jalon H).
impl From<rusqlite::Error> for AppError {
    fn from(e: rusqlite::Error) -> Self {
        AppError::Message(format!("Base de données : {e}"))
    }
}
```

- [ ] **Step 3 : Vérifier**

Sous **WSL** :

```bash
cd /mnt/c/dev/10_ScreenCapt/SceenCapt_app/src-tauri
/mnt/c/Users/djodj/.cargo/bin/cargo.exe test
```

Attendu : `test result: ok. 20 passed` et **aucun `warning:`**.

- [ ] **Step 4 : Commit**

```bash
cd /mnt/c/dev/10_ScreenCapt/SceenCapt_app
git add src-tauri/Cargo.toml src-tauri/Cargo.lock src-tauri/src/error.rs
git commit -m "chore(sp1-H1): dépendance rusqlite (bundled) + conversion d'erreur"
```

---

## Task H2 — `storage/db.rs` + dates ISO + câblage (insertion & lecture)

**Files :**
- Modify: `src-tauri/src/storage/naming.rs`
- Modify: `src-tauri/src/storage/mod.rs`
- Create: `src-tauri/src/storage/db.rs`
- Modify: `src-tauri/src/commands.rs`
- Modify: `src-tauri/src/lib.rs`
- Modify: `src/lib/tauri.ts`

- [ ] **Step 1 : Écrire le test de `iso_timestamp` (TDD)**

Dans `src-tauri/src/storage/naming.rs`, à l'intérieur de `mod tests` (après le
test `timestamp_has_the_expected_shape`), ajouter :

```rust
    #[test]
    fn iso_timestamp_has_the_expected_shape() {
        let ts = iso_timestamp();
        // 19 caractères : AAAA-MM-JJTHH:MM:SS.
        assert_eq!(ts.len(), 19);
        assert_eq!(&ts[4..5], "-");
        assert_eq!(&ts[7..8], "-");
        assert_eq!(&ts[10..11], "T");
        assert_eq!(&ts[13..14], ":");
        assert_eq!(&ts[16..17], ":");
        assert!(
            ts.chars()
                .enumerate()
                .all(|(i, c)| matches!(i, 4 | 7 | 10 | 13 | 16) || c.is_ascii_digit()),
            "horodatage inattendu : {ts}"
        );
    }
```

- [ ] **Step 2 : Lancer le test pour vérifier qu'il échoue**

```bash
cd /mnt/c/dev/10_ScreenCapt/SceenCapt_app/src-tauri
/mnt/c/Users/djodj/.cargo/bin/cargo.exe test iso_timestamp
```

Attendu : **ÉCHEC** de compilation — `cannot find function 'iso_timestamp'`.

- [ ] **Step 3 : Implémenter `iso_timestamp()`**

Dans `src-tauri/src/storage/naming.rs`, **après** la fonction `timestamp()` et
avant `file_name()`, ajouter :

```rust
/// Horodatage ISO 8601 **local** : `AAAA-MM-JJTHH:MM:SS`.
///
/// Écrit dans la colonne `created_at` de la base (jalon H). Comme
/// `timestamp()`, on lit l'heure via `GetLocalTime` : aucune dépendance
/// supplémentaire, et le tri lexicographique reste chronologique.
pub fn iso_timestamp() -> String {
    let t = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
    format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}",
        t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond
    )
}
```

- [ ] **Step 4 : Relancer le test**

```bash
cd /mnt/c/dev/10_ScreenCapt/SceenCapt_app/src-tauri
/mnt/c/Users/djodj/.cargo/bin/cargo.exe test iso_timestamp
```

Attendu : **PASS**.

- [ ] **Step 5 : Déclarer le module `db`**

Dans `src-tauri/src/storage/mod.rs`, remplacer :

```rust
pub mod naming;
pub mod recent;
```

par :

```rust
pub mod db;
pub mod naming;
pub mod recent;
```

- [ ] **Step 6 : Écrire `storage/db.rs` (module complet + tests)**

Créer `src-tauri/src/storage/db.rs` avec le contenu **intégral** ci-dessous.

```rust
//! Base SQLite de la bibliothèque (jalon H).
//!
//! Ce module **indexe** les captures enregistrées : une ligne par fichier
//! (chemin, nom, dimensions, format, date). La base est la **source de vérité
//! en écriture** ; l'affichage de l'Accueil reste assuré par le dossier
//! (`recent.rs`) jusqu'à SP3.
//!
//! La connexion est ouverte **à la demande** par chaque commande : aucun état
//! partagé, aucun verrou. `ensure_schema` est séparée de `connect` — et le cœur
//! `insert`/`list` prend une `&Connection` — pour que les tests travaillent sur
//! une base **en mémoire** (`Connection::open_in_memory`).

use std::path::Path;

use rusqlite::Connection;
use serde::Serialize;
use tauri::Manager;

use crate::error::{AppError, AppResult};
use crate::settings::ExportFormat;

/// Nom du fichier de base, dans le dossier de données de l'application.
const FILE_NAME: &str = "screencapt.db";

/// Schéma v1 (voir `docs/.../phase3-1-architecture.md` §D). Idempotent.
const SCHEMA: &str = "\
CREATE TABLE IF NOT EXISTS captures (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    file_path   TEXT    NOT NULL,
    file_name   TEXT    NOT NULL,
    width       INTEGER NOT NULL,
    height      INTEGER NOT NULL,
    format      TEXT    NOT NULL,
    source_app  TEXT,
    created_at  TEXT    NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_captures_created ON captures(created_at DESC);
";

/// Métadonnées d'une capture indexée (miroir TS `CaptureMeta`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CaptureMeta {
    pub id: i64,
    pub file_path: String,
    pub file_name: String,
    pub width: u32,
    pub height: u32,
    pub format: String,
    pub created_at: String,
}

/// Ouvre la base de l'application, schéma garanti.
pub fn connect(app: &tauri::AppHandle) -> AppResult<Connection> {
    let dir = app
        .path()
        .app_data_dir()
        .map_err(|e| AppError::Message(format!("Dossier de données introuvable : {e}")))?;
    std::fs::create_dir_all(&dir)?;

    let conn = Connection::open(dir.join(FILE_NAME))?;
    ensure_schema(&conn)?;
    Ok(conn)
}

/// Garantit la présence du schéma (idempotent).
pub fn ensure_schema(conn: &Connection) -> AppResult<()> {
    conn.execute_batch(SCHEMA)?;
    Ok(())
}

/// Cœur testable : insère une ligne pour la capture `path`.
///
/// `image` fournit les dimensions ; l'horodatage est pris ici.
pub fn insert(
    conn: &Connection,
    path: &Path,
    image: &image::DynamicImage,
    format: ExportFormat,
) -> AppResult<i64> {
    let file_path = path.to_string_lossy().into_owned();
    let file_name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| file_path.clone());

    conn.execute(
        "INSERT INTO captures \
         (file_path, file_name, width, height, format, source_app, created_at) \
         VALUES (?1, ?2, ?3, ?4, ?5, NULL, ?6)",
        rusqlite::params![
            file_path,
            file_name,
            image.width() as i64,
            image.height() as i64,
            format_token(format),
            crate::storage::naming::iso_timestamp(),
        ],
    )?;

    Ok(conn.last_insert_rowid())
}

/// Ouvre la base puis insère — utilisé par le backend (`save_capture`).
pub fn record(
    app: &tauri::AppHandle,
    path: &Path,
    image: &image::DynamicImage,
    format: ExportFormat,
) -> AppResult<i64> {
    let conn = connect(app)?;
    insert(&conn, path, image, format)
}

/// Liste `limit` lignes à partir de `offset`, filtrées par `query` (sous-chaîne
/// du nom de fichier). `None`/vide → aucune restriction.
pub fn list(
    conn: &Connection,
    limit: usize,
    offset: usize,
    query: Option<&str>,
) -> AppResult<Vec<CaptureMeta>> {
    let query = query.map(str::trim).filter(|q| !q.is_empty());

    let mut stmt = conn.prepare(
        "SELECT id, file_path, file_name, width, height, format, created_at \
         FROM captures \
         WHERE (?1 IS NULL OR file_name LIKE '%' || ?1 || '%') \
         ORDER BY created_at DESC, id DESC \
         LIMIT ?2 OFFSET ?3",
    )?;

    let rows = stmt.query_map(
        rusqlite::params![query, limit as i64, offset as i64],
        |row| {
            // Les colonnes à contrainte NULL sont lues en i64 puis converties :
            // on ne dépend pas d'une implémentation `FromSql` pour `u32`.
            let width: i64 = row.get(3)?;
            let height: i64 = row.get(4)?;
            Ok(CaptureMeta {
                id: row.get(0)?,
                file_path: row.get(1)?,
                file_name: row.get(2)?,
                width: width as u32,
                height: height as u32,
                format: row.get(5)?,
                created_at: row.get(6)?,
            })
        },
    )?;

    let mut out = Vec::new();
    for row in rows {
        out.push(row?);
    }
    Ok(out)
}

/// Token stable pour la colonne `format` (`png`/`jpeg`/`webp`), indépendant de
/// l'extension disque (`jpg`).
fn format_token(format: ExportFormat) -> &'static str {
    match format {
        ExportFormat::Png => "png",
        ExportFormat::Jpeg => "jpeg",
        ExportFormat::Webp => "webp",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Base en mémoire avec le schéma prêt.
    fn memory() -> Connection {
        let conn = Connection::open_in_memory().unwrap();
        ensure_schema(&conn).unwrap();
        conn
    }

    /// Petite image 4×3 (l'encodage n'est pas exercé ici).
    fn tiny() -> image::DynamicImage {
        image::DynamicImage::new_rgba8(4, 3)
    }

    #[test]
    fn insert_then_list_returns_the_row() {
        let conn = memory();
        insert(&conn, Path::new(r"C:\captures\ScreenCapt-a.png"), &tiny(), ExportFormat::Png)
            .unwrap();

        let rows = list(&conn, 10, 0, None).unwrap();

        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].file_name, "ScreenCapt-a.png");
        assert_eq!(rows[0].file_path, r"C:\captures\ScreenCapt-a.png");
        assert_eq!(rows[0].width, 4);
        assert_eq!(rows[0].height, 3);
        assert_eq!(rows[0].format, "png");
        assert!(!rows[0].created_at.is_empty());
    }

    #[test]
    fn list_is_ordered_most_recent_first() {
        let conn = memory();
        insert(&conn, Path::new(r"C:\a.png"), &tiny(), ExportFormat::Png).unwrap();
        insert(&conn, Path::new(r"C:\b.png"), &tiny(), ExportFormat::Jpeg).unwrap();

        let rows = list(&conn, 10, 0, None).unwrap();

        // Même seconde possible : le départage `id DESC` met la dernière en tête.
        assert_eq!(rows[0].file_name, "b.png");
        assert_eq!(rows[1].file_name, "a.png");
    }

    #[test]
    fn list_applies_limit_and_offset() {
        let conn = memory();
        let dir = Path::new(r"C:\captures");
        for name in ["a.png", "b.png", "c.png"] {
            insert(&conn, &dir.join(name), &tiny(), ExportFormat::Png).unwrap();
        }

        let page1 = list(&conn, 2, 0, None).unwrap();
        let page2 = list(&conn, 2, 2, None).unwrap();

        assert_eq!(page1.len(), 2);
        assert_eq!(page2.len(), 1);
        // Ordre id DESC : c, b, a.
        assert_eq!(page1[0].file_name, "c.png");
        assert_eq!(page1[1].file_name, "b.png");
        assert_eq!(page2[0].file_name, "a.png");
    }

    #[test]
    fn list_filters_by_query() {
        let conn = memory();
        insert(&conn, Path::new(r"C:\ScreenCapt-a.png"), &tiny(), ExportFormat::Png).unwrap();
        insert(&conn, Path::new(r"C:\notes.png"), &tiny(), ExportFormat::Png).unwrap();

        let found = list(&conn, 10, 0, Some("ScreenCapt")).unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].file_name, "ScreenCapt-a.png");

        // Vide (espaces) ou `None` → tout.
        assert_eq!(list(&conn, 10, 0, Some("   ")).unwrap().len(), 2);
        assert_eq!(list(&conn, 10, 0, None).unwrap().len(), 2);
    }

    #[test]
    fn ensure_schema_is_idempotent() {
        let conn = memory();
        ensure_schema(&conn).unwrap(); // 2e appel : ne doit pas échouer.
        insert(&conn, Path::new(r"C:\a.png"), &tiny(), ExportFormat::Png).unwrap();
        assert_eq!(list(&conn, 10, 0, None).unwrap().len(), 1);
    }
}
```

- [ ] **Step 7 : Lancer les tests du module**

```bash
cd /mnt/c/dev/10_ScreenCapt/SceenCapt_app/src-tauri
/mnt/c/Users/djodj/.cargo/bin/cargo.exe test storage::db
```

Attendu : **5 passed** (`insert_then_list_returns_the_row`,
`list_is_ordered_most_recent_first`, `list_applies_limit_and_offset`,
`list_filters_by_query`, `ensure_schema_is_idempotent`).

> À ce stade, `connect`/`record`/`CaptureMeta` ne sont **pas encore branchés** :
> les tests suffisent à publier `insert`/`list`. Le câblage (steps 8-11) rend le
> reste utilisé.

- [ ] **Step 8 : Insérer la ligne à l'enregistrement (`save_capture`)**

Dans `src-tauri/src/commands.rs`, dans `save_capture`, remplacer :

```rust
    crate::storage::encode(&image, &dest, settings.format)?;
    Ok(dest.to_string_lossy().into_owned())
}
```

par :

```rust
    crate::storage::encode(&image, &dest, settings.format)?;

    // Indexation BDD — AU MIEUX : une défaillance de la base ne remet PAS en
    // cause l'enregistrement du fichier (le fichier est la donnée essentielle).
    if let Err(e) = crate::storage::db::record(&app, &dest, &image, settings.format) {
        eprintln!("Indexation BDD impossible : {e}");
    }

    Ok(dest.to_string_lossy().into_owned())
}
```

- [ ] **Step 9 : Ajouter la commande `list_captures`**

Dans `src-tauri/src/commands.rs`, **après** la commande `list_recent_captures`,
ajouter :

```rust
/// Liste les captures **indexées** (bibliothèque, branchée en SP3).
///
/// L'Accueil lit toujours le dossier (`list_recent_captures`) ; la base est
/// alimentée en écriture par `save_capture`.
#[tauri::command]
pub fn list_captures(
    app: tauri::AppHandle,
    limit: usize,
    offset: usize,
    query: Option<String>,
) -> AppResult<Vec<crate::storage::db::CaptureMeta>> {
    let conn = crate::storage::db::connect(&app)?;
    crate::storage::db::list(&conn, limit, offset, query.as_deref())
}
```

- [ ] **Step 10 : Enregistrer la commande**

Dans `src-tauri/src/lib.rs`, dans `generate_handler!`, après la ligne
`commands::list_recent_captures,`, ajouter :

```rust
            commands::list_captures,
```

- [ ] **Step 11 : Ajouter le contrat frontend**

Dans `src/lib/tauri.ts`, **après** la fonction `listRecentCaptures` (et son
interface `CaptureFile`), ajouter :

```ts
/** Métadonnées d'une capture indexée (miroir de `storage::db::CaptureMeta`). */
export interface CaptureMeta {
  id: number;
  file_path: string;
  file_name: string;
  width: number;
  height: number;
  format: ExportFormat;
  created_at: string;
}

/** Liste les captures indexées (bibliothèque, branchée en SP3). */
export function listCaptures(
  limit = 50,
  offset = 0,
  query = "",
): Promise<CaptureMeta[]> {
  return invoke<CaptureMeta[]>("list_captures", {
    limit,
    offset,
    query: query || null,
  });
}
```

> `ExportFormat` est déjà déclaré plus bas dans le fichier (`type ExportFormat =
> "png" | "jpeg" | "webp"`) : l'ordre n'a pas d'importance en TypeScript.

- [ ] **Step 12 : Vérifier (Rust + TypeScript)**

Sous **WSL** :

```bash
cd /mnt/c/dev/10_ScreenCapt/SceenCapt_app/src-tauri
/mnt/c/Users/djodj/.cargo/bin/cargo.exe test
```

Attendu : `test result: ok. 26 passed` (20 + 5 `storage::db` + 1 `iso_timestamp`)
et **aucun `warning:`**.

```bash
cd /mnt/c/dev/10_ScreenCapt/SceenCapt_app
npx tsc --noEmit
```

Attendu : **aucune sortie** (succès).

- [ ] **Step 13 : Commit**

```bash
cd /mnt/c/dev/10_ScreenCapt/SceenCapt_app
git add src-tauri/src/storage/db.rs src-tauri/src/storage/mod.rs \
        src-tauri/src/storage/naming.rs src-tauri/src/commands.rs \
        src-tauri/src/lib.rs src/lib/tauri.ts
git commit -m "feat(sp1-H2): base SQLite (db.rs) + insertion à l'enregistrement + list_captures"
```

---

## Task H3 — Roadmap + vérification finale (Windows) + rédaction de la PR

**Files :**
- Modify: `docs/superpowers/plans/2026-11-30-screencapt-sp1-roadmap.md`

- [ ] **Step 1 : Cocher le jalon H dans la roadmap**

Dans `docs/superpowers/plans/2026-11-30-screencapt-sp1-roadmap.md`, remplacer la
section :

```markdown
## Jalon H — Bibliothèque (base)

**H1. `storage/db.rs`** (SQLite) : schéma `captures`, insertion, index.
- Vérif : une ligne est créée par capture.

**H2. Commande `list_captures(limit, offset, query)`** (métadonnées).
- Vérif : renvoie les captures récentes.

> La **fenêtre Bibliothèque complète** (grille, recherche, réédition) relève de
> **SP3**.
```

par :

```markdown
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
```

- [ ] **Step 2 : Vérifier le comportement (Windows)**

Sous **Windows (PowerShell)** :

```powershell
cd C:\dev\10_ScreenCapt\SceenCapt_app
npm run tauri dev
```

1. Capturer (carte **Écran**) → l'aperçu apparaît → **Enregistrer**.
2. Vérifier qu'une ligne a été créée. Ouvrir la base :
   `%APPDATA%\com.djoahp.screencapt\screencapt.db` (client SQLite, ou l'Assistant
   de commandes `sqlite3` si disponible) :
   ```sql
   SELECT id, file_name, width, height, format, created_at FROM captures;
   ```
   Attendu : une ligne par capture enregistrée, `format` = `png`/`jpeg`/`webp`,
   `created_at` au format `AAAA-MM-JJTHH:MM:SS`.
3. Refaire avec une capture **fenêtre** et une capture **zone** : mêmes résultats.
4. **Ne pas** enregistrer (fermer l'aperçu) : **aucune** ligne ne doit
   apparaître.

Build de production :

```powershell
npm run build
```

Attendu : `tsc` silencieux + `vite build` → `dist/` (`✓ built in …`).

- [ ] **Step 3 : Commit**

```bash
cd /mnt/c/dev/10_ScreenCapt/SceenCapt_app
git add docs/superpowers/plans/2026-11-30-screencapt-sp1-roadmap.md
git commit -m "docs(sp1-H3): cocher le jalon H dans la roadmap"
```

- [ ] **Step 4 : PR vers `main` (après accord utilisateur)**

Pousser la branche et ouvrir la PR (merge commit + suppression de branche, comme
pour les jalons précédents) :

```bash
cd /mnt/c/dev/10_ScreenCapt/SceenCapt_app
git push -u origin feat/sp1-jalon-h
gh pr create --base main --head feat/sp1-jalon-h \
  --title "feat(SP1): jalon H — bibliothèque (base SQLite)" \
  --body-file /tmp/opencode/pr-h.md
```

---

## Auto-revue du plan

- **Couverture de la spec :**
  - §2 décisions (écriture seule, `query`, approche 1, insertion au mieux) → H1/H2/H3.
  - §3 emplacement + modèle de connexion → H2 (`connect`, `ensure_schema`).
  - §4 schéma exact → H2 (`SCHEMA`).
  - §5.1 API `db.rs` → H2 (`connect`, `ensure_schema`, `insert`, `record`, `list`,
    `CaptureMeta`).
  - §5.2 `iso_timestamp` → H2 (steps 1-4).
  - §5.3 insertion au mieux dans `save_capture` → H2 (step 8).
  - §5.4 commande `list_captures` → H2 (steps 9-10).
  - §5.5 `From<rusqlite::Error>` → H1 (step 2).
  - §5.6 `lib.rs` → H2 (step 10).
  - §5.7 `Cargo.toml` → H1 (step 1).
  - §6 contrat frontend → H2 (step 11).
  - §7 cas limites → H2 (`record` au mieux ; `query` trim/nul) + H3 (vérif).
  - §8 tests → H2 (6 nouveaux) ; §9 hors périmètre → non implémenté (assumé).
- **Refinement vs spec :** la spec listait `record(app, …)`. Le plan ajoute un
  **cœur testable** `insert(&Connection, …)` dont `record` est l'enveloppe : la
  signature de `record` **reste identique**, mais l'insertion devient testable
  sans `AppHandle` (base en mémoire). Aucun autre écart.
- **Cohérence des types :** `CaptureMeta { id, file_path, file_name, width,
  height, format, created_at }` est identique des deux côtés (Rust snake_case /
  TS snake_case, comme `CaptureFile`). `format_token` produit
  `png`/`jpeg`/`webp`, égal au type TS `ExportFormat`.
- **Pas de placeholder :** chaque étape qui modifie du code contient le code
  exact ; commandes et résultats attendus fournis.
- **Ordre & zéro warning :** H1 introduit la dépendance isolément (trait impl →
  jamais « dead code »). H2 livre `db.rs` **et** son câblage dans la même tâche,
  pour qu'aucun élément public ne reste inutilisé (pas de `#[allow(dead_code)]`
  nécessaire). H3 ne touche que la doc + la vérification.
- **Testabilité sans Windows :** toute la logique BDD est testée en **base
  mémoire** ; seules la vérification visuelle et la création réelle du fichier
  `.db` dépendent de Windows (H3).
