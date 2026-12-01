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
}
