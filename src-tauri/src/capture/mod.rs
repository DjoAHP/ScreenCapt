//! Service de capture d'écran.
//!
//! Ce module regroupe tout ce qui touche à la capture :
//! - `monitor.rs` : énumération des moniteurs (rects, DPI, moniteur du curseur) ;
//! - (à venir) `screen.rs`, `window.rs` et le trait `Capturer`.
//!
//! Principe : le reste du backend dépendra d'une **abstraction** (trait
//! `Capturer`), pas de l'implémentation GDI/WGC, afin de pouvoir la remplacer
//! ou la simuler en test sans toucher au code appelant.

pub mod monitor;
