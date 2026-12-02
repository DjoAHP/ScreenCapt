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
    /// Raccourci de bascule de la barre flottante (ce n'est pas un mode de
    /// capture). `serde(default)` rend un `settings.json` **ancien** (sans ce
    /// champ) lisible : la clé prend sa valeur par défaut, sans migration.
    #[serde(default = "default_floating_bar_hotkey")]
    pub floating_bar: String,
}

/// Valeur par défaut du raccourci de la barre, réutilisée par `Default` et par
/// la désérialisation d'un fichier plus ancien.
fn default_floating_bar_hotkey() -> String {
    "Ctrl+Shift+B".into()
}

impl Default for Hotkeys {
    fn default() -> Self {
        Self {
            screen: "Ctrl+Shift+1".into(),
            window: "Ctrl+Shift+2".into(),
            region: "Ctrl+Shift+3".into(),
            floating_bar: default_floating_bar_hotkey(),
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
    /// Inscrit l'application dans les programmes lancés à l'ouverture de
    /// session Windows. `serde(default)` → un `settings.json` ancien (écrit
    /// avant l'ajout du champ) se relit avec `false`, sans migration.
    #[serde(default)]
    pub autostart: bool,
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
            autostart: false,
        }
    }

    /// Charge les réglages persistés, ou retombe sur les valeurs par défaut si
    /// le fichier est illisible (on ne bloque jamais le démarrage).
    pub fn load_or_default(app: &tauri::AppHandle) -> Self {
        load(app).unwrap_or_else(|_| Settings::defaults(app))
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
        let all = [&h.screen, &h.window, &h.region, &h.floating_bar];
        for (i, a) in all.iter().enumerate() {
            assert!(!a.is_empty());
            for (j, b) in all.iter().enumerate() {
                if i != j {
                    assert_ne!(a, b, "raccourcis identiques : {a} == {b}");
                }
            }
        }
    }

    #[test]
    fn missing_floating_bar_hotkey_falls_back_to_default() {
        // Un `settings.json` écrit AVANT l'ajout du champ (pas de migration).
        let json = r#"{"screen":"Ctrl+Shift+1","window":"Ctrl+Shift+2","region":"Ctrl+Shift+3"}"#;
        let parsed: Hotkeys = serde_json::from_str(json).unwrap();
        assert_eq!(parsed.floating_bar, "Ctrl+Shift+B");
    }

    #[test]
    fn settings_survive_a_json_roundtrip() {
        let original = Settings {
            save_dir: r"C:\Users\demo\Pictures\ScreenCapt".into(),
            format: ExportFormat::Webp,
            hotkeys: Hotkeys::default(),
            autostart: true,
        };
        let json = serde_json::to_string(&original).unwrap();
        let parsed: Settings = serde_json::from_str(&json).unwrap();
        assert_eq!(original, parsed);
    }

    #[test]
    fn missing_autostart_falls_back_to_false() {
        // Un `settings.json` écrit AVANT l'ajout du champ (pas de migration).
        let json = r#"{
            "save_dir": "C:\\x",
            "format": "png",
            "hotkeys": {"screen": "a", "window": "b", "region": "c", "floating_bar": "d"}
        }"#;
        let parsed: Settings = serde_json::from_str(json).unwrap();
        assert!(!parsed.autostart);
    }

    #[test]
    fn settings_roundtrip_preserves_autostart() {
        let original = Settings {
            save_dir: r"C:\x".into(),
            format: ExportFormat::Png,
            hotkeys: Hotkeys::default(),
            autostart: true,
        };
        let json = serde_json::to_string(&original).unwrap();
        let parsed: Settings = serde_json::from_str(&json).unwrap();
        assert!(parsed.autostart);
    }
}
