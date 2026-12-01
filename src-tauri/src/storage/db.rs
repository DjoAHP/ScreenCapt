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
