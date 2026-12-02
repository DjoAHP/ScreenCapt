//! Noms des événements émis du backend (Rust) vers le frontend.
//!
//! Centraliser les noms évite les fautes de frappe et sert de contrat unique
//! entre les deux côtés (voir architecture, Phase 3.1 — section B).

/// Une capture est terminée et disponible à `path` (`CaptureResult`).
pub const CAPTURE_COMPLETED: &str = "capture-completed";

/// L'utilisateur a annulé la sélection de zone.
pub const REGION_CANCELLED: &str = "region-cancelled";

/// L'overlay vient d'être affiché : le front doit relire son mode
/// (`region_info` renvoie les infos de l'écran gelé en zone, `null` en fenêtre).
///
/// Indispensable car la fenêtre `overlay` est **préchargée** au démarrage :
/// sans cet événement, son composant figerait le mode choisi au lancement.
pub const OVERLAY_OPENED: &str = "overlay-opened";

/// Les réglages ont été modifiés (`Settings`).
pub const SETTINGS_CHANGED: &str = "settings-changed";

/// L'éditeur vient d'être ouvert : le front doit (re)charger l'image `path`.
pub const EDITOR_OPENED: &str = "editor-opened";

/// Le menu de la barre système demande l'ouverture directe de l'onglet
/// « Préférences » de la fenêtre principale.
pub const SHOW_PREFERENCES: &str = "show-preferences";
