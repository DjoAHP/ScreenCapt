# ScreenCapt — Phase 2 : Analyse technique

- **Date** : 2026-11-30
- **Statut** : Validé (Phase 2 — Analyse technique)
- **Prérequis** : `2026-11-30-screencapt-design.md` (Phase 1 — Produit)
- **Objet** : choisir les approches Windows/Rust pour chaque brique, avec
  avantages/inconvénients et recommandations.

> 🧠 **Rappel Tauri** : le frontend (React, dans une WebView) et le backend
> Rust communiquent par **commandes** (`invoke` côté front) et **événements**
> (Rust → front). Tout l'accès système vit côté Rust.

---

## 1. Capture « écran complet »

| Approche | Avantages | Inconvénients |
|---|---|---|
| **GDI `BitBlt`** | Très simple, pas de COM | Lent (CPU), renvoie **du noir** sur contenu accéléré/DRM, gère mal HDR, DPI piégeux |
| **DXGI Desktop Duplication** | Le plus rapide (GPU), multi-écrans, base pour la vidéo | Complexe (COM + Direct3D), gestion des pertes d'accès |
| **Windows.Graphics.Capture (WGC)** | API moderne unifiée : **moniteur OU fenêtre**, contenu accéléré géré | WinRT/COM async verbeux, Win10 1903+ |

**Décision : WGC** comme brique principale (couvre écran **et** fenêtre), **GDI**
en repli. **DXGI** réservé à SP4 (vidéo).

### Exemple pédagogique (GDI)

```rust
// Capture écran en GDI (Win32) — illustratif, pas de production.
use windows::Win32::Graphics::Gdi::{
    BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, GetDC,
    SelectObject, SRCCOPY,
};

fn capture_screen_gdi(w: i32, h: i32) -> Option<(Vec<u8>, i32, i32)> {
    unsafe {
        let hdc_screen = GetDC(None);
        let hdc_mem = CreateCompatibleDC(Some(hdc_screen));
        let hbmp = CreateCompatibleBitmap(hdc_screen, w, h);
        let old = SelectObject(hdc_mem, hbmp.into());
        BitBlt(hdc_mem, 0, 0, w, h, Some(hdc_screen), 0, 0, SRCCOPY).ok()?;
        // puis GetDIBits(...) -> Vec<u8>, et nettoyage des ressources GDI.
        Some((Vec::new(), w, h))
    }
}
```

À retenir :
- **`unsafe`** : les appels Win32 sont *unsafe* (Rust ne peut garantir leur sûreté).
- **Nettoyage obligatoire** (`DeleteObject`, `DeleteDC`, `ReleaseDC`) : sinon fuite.
- **`Option`/`Result`** : Rust renvoie `None`/`Err`, jamais `null`.

Ce code « simple » est déjà touffu et fragile → justifie d'encapsuler **WGC une
fois** pour un reste du projet plus sain.

---

## 2. Capture « fenêtre spécifique »

| Approche | Avantages | Inconvénients |
|---|---|---|
| **WGC `CreateForWindow`** | Moderne, propre, **indépendant de l'occlusion** | Complexité WinRT |
| **`PrintWindow` + `PW_RENDERFULLCONTENT`** | Fenêtres hors premier plan, simple | Noir sur apps accélérées |
| **Capture écran + recadrage** | Très simple | Échoue si fenêtre hors écran/masquée |

**Décision : WGC `CreateForWindow`** ; `PrintWindow` en repli. Survol :
`WindowFromPoint` (fenêtre sous le curseur) + `DwmGetWindowAttribute` (bornes réelles).

---

## 3. Overlay de sélection + « gel » de l'écran

| Approche | Avantages | Inconvénients |
|---|---|---|
| **Overlay WebView** (fenêtre Tauri plein écran, dessin en React/Canvas) | Design identique à l'app, réutilise React | Transparence/dpi/clignotement |
| **Overlay natif** (Rust GDI/Direct2D) | Perf, contrôle total | Développement lourd, style à re-coder |

**Décision : overlay WebView + écran gelé.**

1. Au raccourci, **capture immédiate** de l'écran (image figée).
2. Affichage de l'image figée plein écran.
3. Sélection **sur l'image**.

L'affichage d'une **image** (et non du bureau vivant) rend la **transparence
WebView inutile** (son point faible disparaît), stabilise la sélection et permet
une **loupe** précise (zoom sur l'image figée).

---

## 4. Exclusion de l'app de ses propres captures

`SetWindowDisplayAffinity(hwnd, WDA_EXCLUDEFROMCAPTURE)` (Windows 10 2004+) sur
les fenêtres overlay/aperçu. Peu coûteux, très rentable.

---

## 5. DPI & multi-écrans — *le vrai piège*

🧠 **Concept** : résolutions **physiques** (ex. 3840×2160) vs **logiques**
(échelle 150 % → 2560×1440). Souris/fenêtres peuvent mélanger les deux ; le
bureau virtuel peut avoir des coordonnées **négatives**.

Bonnes pratiques **dès le départ** :
- App déclarée **Per-Monitor DPI Awareness v2**.
- **Travailler en pixels physiques en interne**, convertir uniquement à l'affichage.
- Calculer chaque **rect de moniteur** une fois (`EnumDisplayMonitors`/`GetMonitorInfo`).
- Moniteur de capture = celui du **curseur** (`GetCursorPos` + `MonitorFromPoint`).

⚠️ Bâcler ce point = sélections **décalées**, captures **tronquées** (bug
classique des outils de capture).

---

## 6. Raccourcis clavier globaux

| Approche | Avantages | Inconvénients |
|---|---|---|
| **`tauri-plugin-global-shortcut`** | Simple, officiel | Combos réservés Windows impossibles |
| **`RegisterHotKey` natif** | Contrôle total | Plus de code |
| **`global-hotkey`** | Simple, cross-platform | Idem combos réservés |

**Décision : `tauri-plugin-global-shortcut`** (SP1) ; `RegisterHotKey` natif
seulement si besoin de combos particuliers. **Limite** : aucun raccourci sous
*secure desktop* (UAC).

---

## 7. Tray & instance unique

- **Tray** : natif Tauri 2 (`TrayIconBuilder`). Menu : *Zone · Fenêtre · Écran ·
  Ouvrir · Préférences · Quitter*.
- **`tauri-plugin-single-instance`** : une seule instance.

---

## 8. Presse-papier

| Approche | Avantages | Inconvénients |
|---|---|---|
| **`tauri-plugin-clipboard-manager`** | Simple, texte + image | Compatibilité à vérifier |
| **`arboard`** | Rust, images | Idem |
| **Win32 (`CF_DIBV5` + format PNG)** | Compatibilité maximale | Plus lourd |

**Décision : `tauri-plugin-clipboard-manager`** d'abord ; repli **`CF_DIBV5` +
PNG** si un collage échoue. **À tester tôt** (irritant fréquent).

---

## 9. Transfert d'images (IPC)

🚫 Pas de **base64** (capture 4K = plusieurs Mo de texte).

**Décision** : Rust **écrit le fichier**, renvoie le **chemin** ; le front
l'affiche via `convertFileSrc`. Le front manipule des **URL**, pas des octets.

---

## 10. Stockage de la bibliothèque

| Approche | Avantages | Inconvénients |
|---|---|---|
| **Fichiers + SQLite (`rusqlite`)** | Recherche rapide, métadonnées riches | Un peu de SQL |
| **Fichiers + index JSON** | Très simple | Lent à l'échelle, recherche limitée |

**Décision** : fichiers images sur disque + **SQLite** (`rusqlite`).
- Config + base : `%APPDATA%\ScreenCapt\`
- Captures : `Images\ScreenCapt\` (par défaut)

---

## 11. Fils d'exécution (Rust)

La capture est bloquante/coûteuse → exécuter dans une **commande `async`** (ou
`spawn_blocking`) pour **ne pas geler l'UI**. À appliquer dès SP1.

---

## 12. Dépendances retenues (à valider)

| Rôle | Crate / fonction |
|---|---|
| API Win32/WinRT | **`windows`** |
| Encodage PNG/JPEG/WebP, crop | **`image`** |
| Raccourcis globaux | `tauri-plugin-global-shortcut` |
| Presse-papier | `tauri-plugin-clipboard-manager` |
| Instance unique | `tauri-plugin-single-instance` |
| Réglages | `tauri-plugin-store` |
| Dialogue / OS | `tauri-plugin-dialog`, `tauri-plugin-os` |
| Base locale | **`rusqlite`** (+ `serde`) |
| Tray | **intégré Tauri 2** |

> `xcap` (capture prête à l'emploi) = option d'accélération **seulement** si WGC
> s'avère trop lourd à démarrer ; réduit notre contrôle → plutôt non par défaut.

---

## 13. Recommandation globale

> **Capture** : WGC (écran + fenêtre) → repli GDI/PrintWindow · **Overlay** :
> WebView + écran gelé · **Système** : plugins Tauri officiels · **Données** :
> fichiers + SQLite · **IPC** : chemins de fichiers, jamais base64.

---

## 14. Points à trancher en Phase 3

- Organisation des modules Rust (frontières, traits/interfaces).
- Découpage des fenêtres Tauri (principale, overlay, aperçu, éditeur).
- Contrats de commandes/événements entre front et back.
- Design visuel (palette, composants glassmorphism, écrans).
- Schéma de la base SQLite (tables, colonnes).
