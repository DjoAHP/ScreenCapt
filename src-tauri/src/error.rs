//! Type d'erreur applicatif partagé par tout le backend.
//!
//! Plutôt que de renvoyer une `String` opaque au frontend, chaque commande
//! Tauri renvoie `Result<T, AppError>`. Comme `AppError` implémente
//! `serde::Serialize`, le front reçoit un objet structuré `{ kind, message }`.

use std::fmt;

/// Erreur unique de l'application.
#[derive(Debug)]
pub enum AppError {
    /// Fonctionnalité prevue mais pas encore implémentée (jalon à venir).
    NotImplemented(&'static str),
    /// Erreur d'entrée/sortie (fichiers, dossiers, presse-papier…).
    Io(std::io::Error),
    /// Erreur métier générique porteuse d'un message.
    Message(String),
}

impl fmt::Display for AppError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AppError::NotImplemented(what) => write!(f, "Non implémenté : {what}"),
            AppError::Io(e) => write!(f, "Erreur d'E/S : {e}"),
            AppError::Message(m) => write!(f, "{m}"),
        }
    }
}

impl std::error::Error for AppError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            AppError::Io(e) => Some(e),
            _ => None,
        }
    }
}

// Conversion automatique : permet d'utiliser `?` sur des opérations d'E/S.
impl From<std::io::Error> for AppError {
    fn from(e: std::io::Error) -> Self {
        AppError::Io(e)
    }
}

// Conversion automatique : permet d'utiliser `?` sur les opérations
// d'encodage d'image (module `storage`).
impl From<image::ImageError> for AppError {
    fn from(e: image::ImageError) -> Self {
        AppError::Message(format!("Erreur d'image : {e}"))
    }
}

// Conversion automatique : permet d'utiliser `?` sur les opérations SQLite
// (module `storage::db`, jalon H).
impl From<rusqlite::Error> for AppError {
    fn from(e: rusqlite::Error) -> Self {
        AppError::Message(format!("Base de données : {e}"))
    }
}

// Sérialisation vers le frontend : on expose un objet `{ kind, message }`.
impl serde::Serialize for AppError {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        use serde::ser::SerializeStruct;

        let kind = match self {
            AppError::NotImplemented(_) => "not_implemented",
            AppError::Io(_) => "io",
            AppError::Message(_) => "message",
        };

        let mut state = serializer.serialize_struct("AppError", 2)?;
        state.serialize_field("kind", kind)?;
        state.serialize_field("message", &self.to_string())?;
        state.end()
    }
}

/// Alias de commodité pour les signatures de commandes.
pub type AppResult<T> = Result<T, AppError>;
