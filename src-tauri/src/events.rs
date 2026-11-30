//! Noms des événements émis du backend (Rust) vers le frontend.
//!
//! Centraliser les noms évite les fautes de frappe et sert de contrat unique
//! entre les deux côtés (voir architecture, Phase 3.1 — section B).

/// Une capture est terminée et disponible à `path` (`CaptureResult`).
pub const CAPTURE_COMPLETED: &str = "capture-completed";

/// L'utilisateur a annulé la sélection de zone.
pub const REGION_CANCELLED: &str = "region-cancelled";

/// Les réglages ont été modifiés (`Settings`).
pub const SETTINGS_CHANGED: &str = "settings-changed";
