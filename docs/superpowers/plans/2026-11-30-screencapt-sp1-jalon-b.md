# Jalon B — Socle système (Réglages · Tray · Instance unique) — Plan d'implémentation

> **For agentic workers:** étapes en cases à cocher (`- [ ]`). Implémenter
> **une tâche à la fois**, valider, puis commiter. Environnement : **code sous
> WSL**, **build/`tauri dev`/`cargo test` sous Windows (PowerShell)**.

**Goal :** doter ScreenCapt d'un socle système : des **réglages persistants**,
une **icône de barre système (tray)** avec menu, et une **instance unique**.

**Architecture :** trois briques indépendantes ajoutées au backend Tauri :
`settings.rs` (persistance via `tauri-plugin-store`), `tray.rs` (menu natif),
et le plugin `single-instance`. La logique métier (structure des réglages,
valeurs par défaut) reste dans `settings.rs`, sans dépendance à la WebView.

**Tech stack :** Tauri 2.13, `tauri-plugin-store` 2.x, `tauri-plugin-single-instance` 2.x, feature `tray-icon` du crate `tauri`, `serde`/`serde_json`.

**Prérequis à vérifier (PowerShell) :** `rustc --version` → **≥ 1.94** (exigé par
les plugins officiels). Si inférieur : `rustup update`.

**Hors périmètre de ce jalon :** l'**enregistrement des raccourcis** (jalon D),
la **capture de fenêtre/zone** (F, G), le **formulaire de préférences** (E). On
se contente de **stocker** les valeurs et de les exposer via commandes.

---

## Structure des fichiers

| Fichier | Action | Responsabilité |
|---|---|---|
| `src-tauri/src/settings.rs` | **Créer** | Structure `Settings`, valeurs par défaut, `load`/`save` |
| `src-tauri/src/tray.rs` | **Créer** | Icône + menu de la barre système |
| `src-tauri/src/commands.rs` | Modifier | Commandes `get_settings`/`set_settings`, helper `capture_primary_and_copy` |
| `src-tauri/src/lib.rs` | Modifier | Enregistrement des plugins, du tray, des commandes |
| `src-tauri/Cargo.toml` | Modifier | Feature `tray-icon`, plugins store + single-instance |
| `src/lib/tauri.ts` | Modifier | Types `Settings` + wrappers `getSettings`/`setSettings` |
| `src/App.tsx` | Modifier | Petite section « Réglages » pour la vérification manuelle |

**Non modifié volontairement :** `src-tauri/capabilities/default.json`. Les API
`store` utilisées le sont **côté Rust**, qui n'est pas soumis aux *capabilities*
(celles-ci ne gardent que l'IPC/JS). On ajoutera `store:default` au jalon E,
quand le front lira les réglages directement.

---

## Task B1 — Réglages persistants

**Files :**
- Create: `src-tauri/src/settings.rs`
- Modify: `src-tauri/Cargo.toml`
- Modify: `src-tauri/src/commands.rs`
- Modify: `src-tauri/src/lib.rs`
- Modify: `src/lib/tauri.ts`
- Modify: `src/App.tsx`

### Étape 1 : Ajouter la dépendance du plugin store

Dans `src-tauri/Cargo.toml`, section `[dependencies]`, après `tauri-plugin-opener` :

```toml
# Persistance des réglages (fichier JSON géré par Tauri, lisible Rust + JS).
tauri-plugin-store = "2"
```

### Étape 2 : Écrire le module de réglages

Créer `src-tauri/src/settings.rs` :

```rust
//! Réglages persistants de l'application (jalon B1).
//!
//! La persistance s'appuie sur `tauri-plugin-store` : un fichier JSON géré par
//! Tauri, lisible côté Rust comme côté front. La logique « métier » (structure,
//! valeurs par défaut) reste ici, testable sans WebView.

use serde::{Deserialize, Serialize};
use tauri::Manager;
use tauri_plugin_store::StoreExt;

use crate::error::{AppError, AppResult};

/// Nom du fichier de persistance (résolu dans le dossier de données de l'app).
const STORE_FILE: &str = "settings.json";
/// Clé sous laquelle l'objet `Settings` complet est stocké.
const SETTINGS_KEY: &str = "settings";

/// Format de fichier d'export par défaut.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ExportFormat {
    Png,
    Jpeg,
    Webp,
}

impl Default for ExportFormat {
    fn default() -> Self {
        Self::Png
    }
}

/// Raccourcis globaux, un par mode de capture.
///
/// Format « accélérateur » Tauri (ex. `Ctrl+Shift+1`). Ils ne sont **pas**
/// enregistrés ici : l'enregistrement effectif relève du jalon D.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Hotkeys {
    pub screen: String,
    pub window: String,
    pub region: String,
}

impl Default for Hotkeys {
    fn default() -> Self {
        Self {
            screen: "Ctrl+Shift+1".into(),
            window: "Ctrl+Shift+2".into(),
            region: "Ctrl+Shift+3".into(),
        }
    }
}

/// Réglages utilisateur (v1).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Settings {
    /// Dossier où enregistrer les captures.
    pub save_dir: String,
    /// Format d'export par défaut.
    pub format: ExportFormat,
    /// Raccourcis globaux par mode.
    pub hotkeys: Hotkeys,
}

impl Settings {
    /// Valeurs par défaut, en tenant compte du dossier « Images » de Windows.
    pub fn defaults(app: &tauri::AppHandle) -> Self {
        let save_dir = app
            .path()
            .picture_dir()
            .map(|p| p.join("ScreenCapt"))
            .unwrap_or_else(|_| std::path::PathBuf::from("ScreenCapt"))
            .to_string_lossy()
            .into_owned();

        Self {
            save_dir,
            format: ExportFormat::default(),
            hotkeys: Hotkeys::default(),
        }
    }
}

/// Charge les réglages persistés, ou écrit et renvoie les valeurs par défaut au
/// premier lancement.
pub fn load(app: &tauri::AppHandle) -> AppResult<Settings> {
    let store = app.store(STORE_FILE).map_err(store_error)?;

    match store.get(SETTINGS_KEY) {
        Some(value) => serde_json::from_value(value)
            .map_err(|e| AppError::Message(format!("Réglages illisibles : {e}"))),
        None => {
            let defaults = Settings::defaults(app);
            save(app, &defaults)?;
            Ok(defaults)
        }
    }
}

/// Persiste les réglages sur le disque.
pub fn save(app: &tauri::AppHandle, settings: &Settings) -> AppResult<()> {
    let store = app.store(STORE_FILE).map_err(store_error)?;
    let value = serde_json::to_value(settings)
        .map_err(|e| AppError::Message(format!("Réglages non sérialisables : {e}")))?;

    store.set(SETTINGS_KEY, value);
    store
        .save()
        .map_err(|e| AppError::Message(format!("Écriture des réglages impossible : {e}")))?;
    Ok(())
}

/// Message d'erreur homogène pour l'ouverture du fichier de réglages.
fn store_error(e: tauri_plugin_store::Error) -> AppError {
    AppError::Message(format!("Ouverture des réglages impossible : {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_format_is_png() {
        assert_eq!(ExportFormat::default(), ExportFormat::Png);
    }

    #[test]
    fn default_hotkeys_are_distinct() {
        let h = Hotkeys::default();
        assert_ne!(h.screen, h.window);
        assert_ne!(h.window, h.region);
    }

    #[test]
    fn settings_survive_a_json_roundtrip() {
        let original = Settings {
            save_dir: r"C:\Users\demo\Pictures\ScreenCapt".into(),
            format: ExportFormat::Webp,
            hotkeys: Hotkeys::default(),
        };
        let json = serde_json::to_string(&original).unwrap();
        let parsed: Settings = serde_json::from_str(&json).unwrap();
        assert_eq!(original, parsed);
    }
}
```

### Étape 3 : Déclarer le module et exposer les commandes

Dans `src-tauri/src/lib.rs`, ajouter le module (à côté de `mod clipboard;`) :

```rust
mod settings;
```

Dans `src-tauri/src/commands.rs`, ajouter en fin de fichier :

```rust
/// Renvoie les réglages persistés (ou les valeurs par défaut au 1er lancement).
#[tauri::command]
pub fn get_settings(app: tauri::AppHandle) -> AppResult<crate::settings::Settings> {
    crate::settings::load(&app)
}

/// Persiste les réglages fournis par le frontend.
#[tauri::command]
pub fn set_settings(
    app: tauri::AppHandle,
    settings: crate::settings::Settings,
) -> AppResult<()> {
    crate::settings::save(&app, &settings)
}
```

Dans `src-tauri/src/lib.rs`, enregistrer le plugin **avant** `tauri_plugin_opener`
et ajouter les commandes :

```rust
        .plugin(tauri_plugin_store::Builder::default().build())
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![
            commands::ping,
            commands::list_monitors,
            commands::monitor_under_cursor,
            commands::capture_primary_screen,
            commands::copy_primary_screen,
            commands::get_settings,
            commands::set_settings,
        ])
```

### Étape 4 : Exposer les réglages au frontend

Dans `src/lib/tauri.ts`, ajouter :

```ts
/** Format de fichier d'export. */
export type ExportFormat = "png" | "jpeg" | "webp";

/** Raccourcis globaux par mode (format accélérateur Tauri). */
export interface Hotkeys {
  screen: string;
  window: string;
  region: string;
}

/** Réglages persistés de l'application. */
export interface Settings {
  save_dir: string;
  format: ExportFormat;
  hotkeys: Hotkeys;
}

/** Lit les réglages persistés côté Rust. */
export function getSettings(): Promise<Settings> {
  return invoke<Settings>("get_settings");
}

/** Écrit les réglages côté Rust (persistance immédiate). */
export function setSettings(settings: Settings): Promise<void> {
  return invoke<void>("set_settings", { settings });
}
```

Dans `src/App.tsx`, ajouter l'import, l'état et une petite section de test :

```tsx
// dans les imports depuis "./lib/tauri" :
  getSettings,
  setSettings,
  type ExportFormat,
  type Settings,
```

```tsx
// état :
  const [settings, setSettings] = useState<Settings | null>(null);
```

```tsx
// au montage (dans le useEffect existant) :
    getSettings()
      .then(setSettings)
      .catch((e) => setError(String(e)));
```

```tsx
// une fonction qui fait tourner le format pour prouver la persistance :
  const FORMATS: ExportFormat[] = ["png", "jpeg", "webp"];

  async function cycleFormat() {
    if (!settings) return;
    const next = FORMATS[(FORMATS.indexOf(settings.format) + 1) % FORMATS.length];
    const updated = { ...settings, format: next };
    try {
      await setSettings(updated);
      setSettings(updated);
      setError("");
    } catch (e) {
      setError(String(e));
    }
  }
```

```tsx
// une section à insérer après le bloc `{capture && ( ... )}`, avant `{error && ...}` :
      {settings && (
        <section className="glass-card mx-auto mt-5 max-w-3xl p-4 text-[13px]">
          <p className="font-semibold">Réglages</p>
          <p className="mt-1 text-muted">Dossier : {settings.save_dir}</p>
          <div className="mt-2 flex items-center gap-3">
            <span className="text-muted">Format : {settings.format}</span>
            <button
              type="button"
              onClick={cycleFormat}
              className="rounded-[10px] border border-white/15 bg-white/5 px-3 py-1 font-semibold transition hover:bg-white/10 active:scale-[0.98]"
            >
              Changer le format
            </button>
          </div>
        </section>
      )}
```

### Étape 5 : Vérifier la compilation et les tests (PowerShell)

```powershell
cd C:\dev\10_ScreenCapt\SceenCapt_app
npx tsc --noEmit            # front : doit sortir sans erreur
cd src-tauri
cargo test                   # tests unitaires de settings.rs
```

Attendu : `tsc` silencieux ; `cargo test` → `test result: ok. 3 passed`.
(Si `cargo test` se plaint de `../dist` absent : lancer `npm run build` une fois
puis relancer.)

### Étape 6 : Vérifier la persistance (PowerShell)

```powershell
npm run tauri dev
```

1. La section **Réglages** affiche un dossier `...\Pictures\ScreenCapt` et le format `png`.
2. Cliquer **« Changer le format »** plusieurs fois (png → jpeg → webp …).
3. **Fermer** l'application, relancer `npm run tauri dev` : le format choisi est **conservé**.
4. Contrôle disque : le fichier existe sous
   `%APPDATA%\com.djoahp.screencapt\settings.json`.

### Étape 7 : Commit

```bash
git add src-tauri/src/settings.rs src-tauri/src/commands.rs src-tauri/src/lib.rs \
        src-tauri/Cargo.toml src-tauri/Cargo.lock src/lib/tauri.ts src/App.tsx
git -c user.name="DjoAHP" -c user.email="djo@local" commit -m "feat(sp1-B1): reglages persistants (tauri-plugin-store) + commandes get/set_settings"
```

---

## Task B2 — Icône de barre système (tray)

**Files :**
- Modify: `src-tauri/Cargo.toml`
- Create: `src-tauri/src/tray.rs`
- Modify: `src-tauri/src/commands.rs`
- Modify: `src-tauri/src/lib.rs`

### Étape 1 : Activer la feature `tray-icon`

Dans `src-tauri/Cargo.toml`, remplacer la ligne `tauri = ...` par :

```toml
tauri = { version = "2", features = ["protocol-asset", "image-png", "tray-icon"] }
```

### Étape 2 : Extraire la capture+copie réutilisable

Le menu du tray doit pouvoir déclencher la capture, mais il ne dispose pas d'un
appel `invoke`. On expose donc la logique comme fonction publique, que la
commande et le tray partagent.

Dans `src-tauri/src/commands.rs`, remplacer la commande `copy_primary_screen`
existante par :

```rust
/// Capture le moniteur principal ET copie l'image dans le presse-papier.
/// Réutilisé par la commande front ET par le menu du tray.
pub fn capture_primary_and_copy() -> AppResult<(i32, i32)> {
    let image = capture_primary_image()?;
    let (w, h) = (image.width, image.height);
    crate::clipboard::copy_image(&image)?;
    Ok((w, h))
}

#[tauri::command]
pub fn copy_primary_screen() -> AppResult<(i32, i32)> {
    capture_primary_and_copy()
}
```

### Étape 3 : Écrire le module tray

Créer `src-tauri/src/tray.rs` :

```rust
//! Icône et menu de la barre système (jalon B2).
//!
//! Le menu offre l'accès rapide aux modes de capture (les modes fenêtre et zone
//! seront activés aux jalons F et G), à la fenêtre principale et à la sortie.

use tauri::{
    menu::{Menu, MenuItem, PredefinedMenuItem},
    tray::TrayIconBuilder,
    App, AppHandle, Manager,
};

/// Identifiants des entrées du menu (contrat interne stable).
pub const ID_OPEN: &str = "tray-open";
pub const ID_SCREEN: &str = "tray-screen";
pub const ID_WINDOW: &str = "tray-window";
pub const ID_REGION: &str = "tray-region";
pub const ID_SETTINGS: &str = "tray-settings";
pub const ID_QUIT: &str = "tray-quit";

/// Construit l'icône de la barre système et son menu déroulant.
pub fn init(app: &App) -> tauri::Result<()> {
    let open = MenuItem::with_id(app, ID_OPEN, "Ouvrir ScreenCapt", true, None::<&str>)?;
    let screen = MenuItem::with_id(app, ID_SCREEN, "Capturer l'écran", true, None::<&str>)?;
    // Jalons F et G à venir : on désactive pour ne pas promettre un faux résultat.
    let window = MenuItem::with_id(app, ID_WINDOW, "Capturer une fenêtre", false, None::<&str>)?;
    let region = MenuItem::with_id(app, ID_REGION, "Capturer une zone", false, None::<&str>)?;
    let settings = MenuItem::with_id(app, ID_SETTINGS, "Préférences", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, ID_QUIT, "Quitter", true, None::<&str>)?;
    let separator = PredefinedMenuItem::separator(app)?;

    let menu = Menu::with_items(
        app,
        &[&open, &screen, &window, &region, &separator, &settings, &quit],
    )?;

    TrayIconBuilder::new()
        .icon(app.default_window_icon().expect("icône d'application absente").clone())
        .tooltip("ScreenCapt")
        .menu(&menu)
        .on_menu_event(|app, event| handle_menu(app, event.id.as_ref()))
        .build(app)?;

    Ok(())
}

/// Répartit les clics du menu vers l'action correspondante.
fn handle_menu(app: &AppHandle, id: &str) {
    match id {
        ID_OPEN | ID_SETTINGS => focus_main(app),
        ID_SCREEN => {
            if let Err(e) = crate::commands::capture_primary_and_copy() {
                eprintln!("Capture depuis le tray impossible : {e}");
            }
        }
        ID_QUIT => app.exit(0),
        _ => {}
    }
}

/// Ramène la fenêtre principale au premier plan.
fn focus_main(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.set_focus();
    }
}
```

### Étape 4 : Brancher le tray dans la composition

Dans `src-tauri/src/lib.rs` :

```rust
mod tray;
```

Et dans le hook `setup`, après le bloc de configuration du titre/icône, avant
`Ok(())` :

```rust
            // Icône de la barre système + menu.
            crate::tray::init(app)?;
```

### Étape 5 : Vérifier (PowerShell)

```powershell
cd C:\dev\10_ScreenCapt\SceenCapt_app
npm run tauri dev
```

1. Une **icône** apparaît dans la zone de notification (barre système).
2. Un **clic** dessus ouvre le menu : *Ouvrir ScreenCapt · Capturer l'écran ·
   Capturer une fenêtre (grisé) · Capturer une zone (grisé) · Préférences ·
   Quitter*.
3. **« Quitter »** ferme bien l'application.
4. **« Capturer l'écran »** place une capture dans le presse-papier (coller dans
   Paint pour vérifier).

### Étape 6 : Commit

```bash
git add src-tauri/src/tray.rs src-tauri/src/commands.rs src-tauri/src/lib.rs \
        src-tauri/Cargo.toml src-tauri/Cargo.lock
git -c user.name="DjoAHP" -c user.email="djo@local" commit -m "feat(sp1-B2): icone et menu de la barre systeme (tray)"
```

---

## Task B3 — Instance unique

**Files :**
- Modify: `src-tauri/Cargo.toml`
- Modify: `src-tauri/src/lib.rs`

### Étape 1 : Ajouter la dépendance

Dans `src-tauri/Cargo.toml`, `[dependencies]` :

```toml
# Empêche deux instances simultanées ; la 2e relance ramène la fenêtre existante.
# Doit être enregistré comme PREMIER plugin.
tauri-plugin-single-instance = "2"
```

### Étape 2 : Enregistrer le plugin **en premier**

Dans `src-tauri/src/lib.rs`, la construction du builder : le plugin
`single-instance` **doit** précéder tous les autres.

```rust
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            // Une 2e instance a été détectée puis fermée : on remonte la nôtre.
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.show();
                let _ = window.set_focus();
            }
        }))
        .plugin(tauri_plugin_store::Builder::default().build())
        .plugin(tauri_plugin_opener::init())
```

> ℹ️ Ce plugin n'expose **aucune API JavaScript** : il ne nécessite donc **aucune**
> modification de `capabilities/default.json`.

### Étape 3 : Vérifier (PowerShell)

```powershell
cd C:\dev\10_ScreenCapt\SceenCapt_app
npm run tauri dev
```

Puis, dans un **second** terminal, relancer la **même** commande : au lieu
d'ouvrir une 2e fenêtre, la fenêtre existante **revient au premier plan** et le
processus doublon se termine. (Sous `tauri dev`, fermer le 2e terminal suffit à
arrêter le watcher.)

### Étape 4 : Commit

```bash
git add src-tauri/src/lib.rs src-tauri/Cargo.toml src-tauri/Cargo.lock
git -c user.name="DjoAHP" -c user.email="djo@local" commit -m "feat(sp1-B3): instance unique (tauri-plugin-single-instance)"
```

---

## Critères d'acceptation du jalon B

- Les réglages (dossier, format, raccourcis) sont **persistés** entre deux lancements et exposés par `get_settings`/`set_settings`.
- Une **icône de barre système** affiche le menu attendu ; « Quitter » ferme l'app ; « Capturer l'écran » copie dans le presse-papier.
- Lancer une **2e instance** ramène la fenêtre existante au premier plan.
- `npx tsc --noEmit` propre · `cargo test` : 3 tests `settings` au vert.

## Risques et parades

| Risque | Parade |
|---|---|
| Toolchain Rust < 1.94 | `rustup update` avant de commencer |
| `cargo test` bloqué par `../dist` manquant | lancer `npm run build` une fois |
| Icône de tray absente | `default_window_icon()` s'appuie sur `icons/` du bundle (déjà régénéré) |
| Conflit d'identifiant de plugin | `single-instance` **toujours** en premier dans le builder |

## Suite (hors de ce plan)

Après validation du jalon B : **Jalon D** (fenêtre d'aperçu flottant + raccourcis
globaux, en s'appuyant sur les chaînes de `settings.hotkeys`), puis **E**
(enregistrement + préférences UI), **F**, **G**, **H**.
