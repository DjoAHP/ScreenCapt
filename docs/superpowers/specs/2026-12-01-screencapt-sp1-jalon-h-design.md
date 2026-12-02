# ScreenCapt — SP1 · Jalon H — Bibliothèque (base SQLite) — Spécification

> ⚠️ **Fonctionnalité retirée le 2026-12-02.** Le jalon H a été **implémenté puis
> supprimé** : décision de ne pas livrer la bibliothèque indexée. Le code
> (`storage/db.rs`, dépendance `rusqlite`, commande `list_captures`) n'existe
> plus. Ce document est conservé comme référence historique.

> Statut : **conception validée** (à implémenter après plan détaillé et accord).
> Dépend de : jalons C/D (capture + enregistrement), E (dossier d'enregistrement,
> Accueil), F/G (captures fenêtre/zone — mêmes points d'enregistrement).
> Dernière mise à jour : 2026-12-01.

---

## 1. Objectif

Poser la **fondation de la bibliothèque** : une base **SQLite** qui **indexe**
chaque capture **enregistrée** (métadonnées : chemin, nom, dimensions, format,
date), et une commande `list_captures(limit, offset, query)` pour la relire.

C'est la brique préparatoire de **SP3** (fenêtre Bibliothèque complète :
grille, recherche, réédition d'annotations). En SP1, la base est **la source de
vérité en écriture** ; l'**affichage** reste assuré par le dossier (voir §2).

Critères d'acceptation SP1 correspondants : « Bibliothèque : insertion + liste »,
et le socle de données nécessaire à la persistance des captures.

---

## 2. Décisions cadrées (accord utilisateur)

| Sujet | Décision |
|---|---|
| Rôle de la base en SP1 | **Écriture seule + commande prête.** Une ligne est insérée à chaque enregistrement. `list_captures` est livrée et testée mais **l'Accueil continue de lire le dossier** (`list_recent_captures`). La base devient la source de vérité en **SP3**. |
| Recherche | `list_captures(limit, offset, query)` **avec** `query` : filtre `LIKE` simple sur le nom de fichier. Signature stable (contrat public), branchée à l'UI en SP3. |
| Approche technique | **`rusqlite` direct**, connexion **ouverte à la demande** par chaque commande (aucun état partagé, aucun verrou global). |
| Insertion | **Au mieux** : une défaillance de la base **n'annule jamais** l'enregistrement du fichier (le fichier est la donnée essentielle). |
| Périmètre base | **Schéma déjà validé** dans l'architecture (§D) repris **à l'identique**. Aucune colonne ajoutée. |

---

## 3. Architecture

### 3.1 Place dans le backend

La base vit dans le module `storage/db.rs`, à côté de `naming.rs` (noms de
fichiers) et `recent.rs` (lecture du dossier) :

```
storage/
├── mod.rs      # encode() (formats d'export) + module db déclaré
├── naming.rs   # noms de fichiers + iso_timestamp()
├── recent.rs   # lecture du dossier (Accueil, inchangé)
└── db.rs       # NOUVEAU — schéma + insertion + lecture (SQLite)
```

Aucune nouvelle fenêtre Tauri : il s'agit uniquement de persistance côté Rust,
exposée par des commandes minces.

### 3.2 Emplacement du fichier de base

`%APPDATA%\com.djoahp.screencapt\screencapt.db` — résolu par
`app.path().app_data_dir()`, **le même dossier** que `settings.json`. Le dossier
est créé s'il n'existe pas.

### 3.3 Modèle de connexion

Chaque commande qui touche la base ouvre une **connexion courte** :

```
connect(app) → Connection   (crée le dossier + garantit le schéma) → requête → Drop
```

- Pas d'état partagé, pas de `Mutex`, pas de verrou global.
- `ensure_schema` est **séparée** de `connect` : les tests l'appliquent à une
  base **en mémoire** (`Connection::open_in_memory()`), sans dossier ni WebView.
- Overhead d'ouverture SQLite ≈ négligeable ; bénéfice : simplicité et
  testabilité.

---

## 4. Schéma SQLite (v1)

Reprise **exacte** du schéma de `phase3-1-architecture.md` (§D) :

```sql
CREATE TABLE IF NOT EXISTS captures (
  id          INTEGER PRIMARY KEY AUTOINCREMENT,
  file_path   TEXT    NOT NULL,          -- chemin du fichier sur disque
  file_name   TEXT    NOT NULL,          -- nom du fichier seul
  width       INTEGER NOT NULL,
  height      INTEGER NOT NULL,
  format      TEXT    NOT NULL,          -- 'png' | 'jpeg' | 'webp'
  source_app  TEXT,                      -- app capturée ; NULL en v1 (voir §6)
  created_at  TEXT    NOT NULL           -- ISO 8601 LOCAL, ex. 2026-12-01T18:30:45
);

CREATE INDEX IF NOT EXISTS idx_captures_created ON captures(created_at DESC);
```

- `IF NOT EXISTS` sur les deux instructions → **idempotent** : la base peut être
  ouverte à chaque appel sans erreur ni recréation.
- **`created_at`** : texte ISO 8601 **local**, produit via l'API Windows
  `GetLocalTime` **déjà utilisée** par `naming.rs`. **Aucune dépendance**
  (`chrono`/`time`) ajoutée, et le tri lexicographique = tri chronologique.
- Les **réglages** ne vivent **pas** dans la base (ils restent dans
  `tauri-plugin-store`).

---

## 5. Composants backend (Rust)

### 5.1 `storage/db.rs` (nouveau) — API

```rust
/// Connexion courte à la base, schéma garanti. Appelée par les commandes.
pub fn connect(app: &tauri::AppHandle) -> AppResult<Connection>;

/// Garantit la présence du schéma (idempotent). Séparée pour les tests.
pub fn ensure_schema(conn: &Connection) -> AppResult<()>;

/// Insère une ligne pour la capture qui vient d'être écrite sur disque.
pub fn record(
    app: &tauri::AppHandle,
    path: &Path,
    image: &DynamicImage,
    format: ExportFormat,
) -> AppResult<i64>;

/// Liste `limit` métadonnées à partir de `offset`, filtrées par `query`.
pub fn list(
    conn: &Connection,
    limit: usize,
    offset: usize,
    query: Option<&str>,
) -> AppResult<Vec<CaptureMeta>>;
```

Types exposés au front :

```rust
/// Métadonnées d'une capture indexée (miroir TS `CaptureMeta`).
#[derive(Debug, Clone, Serialize)]
pub struct CaptureMeta {
    pub id: i64,
    pub file_path: String,
    pub file_name: String,
    pub width: u32,
    pub height: u32,
    pub format: String,
    pub created_at: String,
}
```

Points d'implémentation :

- `record` calcule `file_name` (depuis `path`), `width`/`height` (depuis
  `image`), `format` (token `png`/`jpeg`/`webp`) et `created_at`
  (`naming::iso_timestamp()`), puis exécute un `INSERT` **paramétré**.
- `list` construit la requête selon `query` (voir §5.4) avec **paramètres liés**
  (`?1`, `?2`, `?3`) — jamais de concaténation SQL.
- Les requêtes préparées utilisent `conn.prepare(...)` + `query_map(...)` ; la
  connexion se referme en fin de portée (`Drop`).

### 5.2 `storage/naming.rs` — ajout

```rust
/// Horodatage ISO 8601 **local** : `AAAA-MM-JJTHH:MM:SS`.
pub fn iso_timestamp() -> String;
```

Réutilise `GetLocalTime` (déjà importé) et formate les mêmes champs que
`timestamp()`, mais avec les séparateurs ISO. C'est le seul ajout au module.

### 5.3 `commands.rs` — insertion dans `save_capture`

Après l'écriture réussie du fichier final :

```rust
crate::storage::encode(&image, &dest, settings.format)?;

// Indexation BDD — AU MIEUX : une défaillance ne remet pas en cause
// l'enregistrement du fichier.
if let Err(e) = crate::storage::db::record(&app, &dest, &image, settings.format) {
    eprintln!("Indexation BDD impossible : {e}");
}

Ok(dest.to_string_lossy().into_owned())
```

- **Seules les captures réellement enregistrées** sont indexées : les PNG
  temporaires de l'aperçu (avant clic sur « Enregistrer ») ne le sont **pas**.

### 5.4 Commande `list_captures`

```rust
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

Requête SQL (paramétrée) :

```sql
SELECT id, file_path, file_name, width, height, format, created_at
FROM captures
WHERE (?1 IS NULL OR file_name LIKE '%' || ?1 || '%')
ORDER BY created_at DESC, id DESC
LIMIT ?2 OFFSET ?3;
```

- `query` **nul** → aucune restriction.
- Tri **décroissant** + `id DESC` en second : départage fiable quand deux
  captures partagent la même seconde (résolution de `created_at` = 1 s).

### 5.5 `error.rs` — conversion

```rust
impl From<rusqlite::Error> for AppError {
    fn from(e: rusqlite::Error) -> Self {
        AppError::Message(format!("Base de données : {e}"))
    }
}
```

La forme sérialisée de `AppError` (`{ kind, message }`) est **inchangée**.

### 5.6 `lib.rs` — enregistrement

`commands::list_captures` ajouté à `generate_handler!`.

### 5.7 `Cargo.toml` — dépendance

```toml
# Base SQLite de la bibliothèque (jalon H). `bundled` compile SQLite DANS le
# binaire : aucun sqlite3.dll à fournir (Windows).
rusqlite = { version = "0.43", features = ["bundled"] }
```

`bundled` requiert un compilateur C au build — **déjà requis** par Tauri (MSVC
Build Tools). `rusqlite 0.43` exige Rust ≥ 1.89 ; l'environnement courant
(`rustc 1.99.1`) est compatible.

---

## 6. Composants frontend

Minimal — l'Accueil **ne change pas**. On ajoute seulement le **contrat** dans
`lib/tauri.ts` (cohérent avec les autres commandes) :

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

/** Liste les captures indexées (bibliothèque, SP3). */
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

Aucun composant React n'appelle encore `listCaptures` : il sera branché par la
fenêtre Bibliothèque (SP3).

---

## 7. Flux & cas limites

1. **Enregistrement** (`save_capture`) → fichier écrit → **insertion** d'une
   ligne. Si l'insertion échoue : fichier conservé, erreur **journalisée**.
2. **Dimensions** : lues sur `DynamicImage` (largeur/hauteur **physiques**),
   identiques à celles du fichier exporté.
3. **Format** : token stable `png`/`jpeg`/`webp` (indépendant de l'extension
   `jpg` utilisée sur le disque).
4. **`source_app`** : **NULL** en v1 (l'aperçu ne connaît plus la fenêtre
   d'origine au moment de l'enregistrement ; rien n'affiche ce champ avant SP3).
5. **`query`** : `None`/vide → tout ; sinon `LIKE '%q%'` sur `file_name`.
   Aucun échappement des caractères `%`/`_` (recherche simple, non critique).
6. **Base inaccessible** : `list_captures` remonte une erreur structurée ;
   l'enregistrement, lui, n'échoue jamais à cause de la base.

---

## 8. Tests & vérifications

### 8.1 Tests Rust (base en mémoire, sans disque)

- `insert_then_list_returns_the_row` — champs corrects après insertion.
- `list_is_ordered_most_recent_first` — tri `created_at DESC`.
- `list_applies_limit_and_offset` — pagination correcte.
- `list_filters_by_query` — `query` restreint ; `None` renvoie tout.
- `ensure_schema_is_idempotent` — double appel sans erreur.
- `naming::iso_timestamp_has_the_expected_shape` — `AAAA-MM-JJTHH:MM:SS`.
- Aucune régression : les **20** tests existants restent verts.

### 8.2 Vérification manuelle (Windows)

- `npm run tauri dev` : capturer → **Enregistrer** → vérifier qu'une ligne est
  créée dans `%APPDATA%\com.djoahp.screencapt\screencapt.db` (via un client
  SQLite, ou en ajoutant temporairement un appel de test).
- `npm run build` : `tsc` silencieux + `vite build` → `dist/`.

---

## 9. Hors périmètre (assumé)

- Fenêtre **Bibliothèque** complète : grille, recherche visuelle, réédition
  (SP3).
- **Backfill** des captures déjà présentes sur le disque (la base démarre vide ;
  seules les nouvelles captures enregistrées y figurent).
- Favoris, tags, suppression, réédition d'annotations (SP3+).
- Alimentation de `source_app` (SP3+, quand l'aperçu propagera sa source).
- Suppression automatique des lignes dont le fichier a disparu (SP3).
