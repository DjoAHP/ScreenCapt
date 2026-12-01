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
}
