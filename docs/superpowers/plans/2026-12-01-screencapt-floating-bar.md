# Barre flottante des modes — Plan d'implémentation

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development
> (recommandé) ou superpowers:executing-plans pour exécuter ce plan **tâche par
> tâche**.
>
> Ce document est le plan détaillé du sous-projet **« barre flottante des
> modes »**. Implémenter **tâche par tâche**, en s'arrêtant pour vérification. Le
> code s'édite sous **WSL** ; `cargo` est invocable depuis WSL via
> `/mnt/c/Users/djodj/.cargo/bin/cargo.exe` ; `npm run tauri dev` / `npm run build`
> se lancent sous **Windows (PowerShell)**.

**Goal :** livrer une **barre flottante** (pill horizontale haut-centrée) offrant
un accès rapide aux modes **Écran · Fenêtre · Zone**, affichée/masquée par un
**raccourci global** (`Ctrl+Shift+B`), qui se masque dès qu'un mode est choisi.

**Architecture :** nouvelle **fenêtre Tauri** `floating-bar` (mêmes options que
`preview` + protection capture) servie par un composant React dédié. Côté Rust :
un module `floating.rs` sépare la **géométrie pure** (`placement`) des **effets
système** (`show`/`hide`/`toggle`) ; un module `modes.rs` devient la **source
unique** des modes de capture (clés + déclenchement), partagée par les
raccourcis, le tray et la barre. Aucune logique de capture n'est dupliquée.

**Tech Stack :** React, TypeScript, Tailwind CSS, Tauri 2, Rust.

**Spec de référence :** `docs/superpowers/specs/2026-12-01-screencapt-floating-bar-design.md`.

**Hors périmètre (assumé) :** bouton « Différé » (SP1.5), repositionnement par
glisser, animations, position persistée, thème clair.

---

## Structure des fichiers

| Fichier | Rôle | Action |
|---|---|---|
| `src-tauri/src/modes.rs` | source unique des modes (clés + `trigger`) | **Créer** |
| `src-tauri/src/floating.rs` | géométrie + affichage de la barre | **Créer** |
| `src-tauri/src/hotkeys.rs` | consts déplacées, mode « barre » | Modifier |
| `src-tauri/src/tray.rs` | menu via `modes::trigger` | Modifier |
| `src-tauri/src/settings.rs` | champ `hotkeys.floating_bar` | Modifier |
| `src-tauri/src/commands.rs` | commandes barre + application du raccourci | Modifier |
| `src-tauri/src/lib.rs` | modules + enregistrement des commandes | Modifier |
| `src-tauri/tauri.conf.json` | fenêtre `floating-bar` | Modifier |
| `src-tauri/capabilities/default.json` | autoriser la fenêtre | Modifier |
| `src/main.tsx` | routage du label `floating-bar` | Modifier |
| `src/index.css` | classe `.window-floating-bar` | Modifier |
| `src/lib/tauri.ts` | type + wrappers + champ `Hotkeys` | Modifier |
| `src/windows/FloatingBarWindow.tsx` | la pill (composant) | **Créer** |
| `src/views/PreferencesView.tsx` | champ raccourci barre | Modifier |

> `package.json` / `Cargo.toml` ne changent **pas** : aucune dépendance nouvelle.

---

## Task 1 — Source unique des modes (`modes.rs`) + refactor tray/hotkeys/commands

**Files :**
- Create: `src-tauri/src/modes.rs`
- Modify: `src-tauri/src/lib.rs`
- Modify: `src-tauri/src/hotkeys.rs`
- Modify: `src-tauri/src/tray.rs`
- Modify: `src-tauri/src/commands.rs`

- [ ] **Step 1 : Créer `src-tauri/src/modes.rs`**

Créer le fichier avec le contenu **intégral** ci-dessous.

```rust
//! Modes de capture : **source unique** (clé stable + déclenchement).
//!
//! Les raccourcis (`hotkeys.rs`), le menu du tray (`tray.rs`) et la barre
//! flottante (`floating_bar_run`) déclenchent tous un mode par `trigger` : une
//! seule logique à maintenir. Le mode « barre flottante » n'est **pas** un mode
//! de capture : il est géré à part (bascule, cf. `hotkeys.rs`).

use tauri::AppHandle;

use crate::error::{AppError, AppResult};

/// Clés stables des modes de capture.
pub const SCREEN: &str = "screen";
pub const WINDOW: &str = "window";
pub const REGION: &str = "region";

/// Déclenche le flux du mode demandé.
///
/// - [`SCREEN`] : capture du moniteur actif + aperçu ;
/// - [`WINDOW`] : ouverture du sélecteur de fenêtre ;
/// - [`REGION`] : ouverture du sélecteur de zone.
///
/// Tout autre mode est une erreur (contrat interne).
pub fn trigger(app: &AppHandle, mode: &str) -> AppResult<()> {
    match mode {
        SCREEN => crate::commands::capture_screen_and_show(app).map(|_| ()),
        WINDOW => crate::overlay::show_window(app),
        REGION => crate::overlay::show_region(app),
        other => Err(AppError::Message(format!(
            "Mode de capture inconnu : « {other} »"
        ))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mode_keys_are_distinct_and_non_empty() {
        assert!(!SCREEN.is_empty());
        assert_ne!(SCREEN, WINDOW);
        assert_ne!(WINDOW, REGION);
    }
}
```

- [ ] **Step 2 : Déclarer le module dans `lib.rs`**

Dans `src-tauri/src/lib.rs`, remplacer :

```rust
mod hotkeys;
mod overlay;
```

par :

```rust
mod hotkeys;
mod modes;
mod overlay;
```

- [ ] **Step 3 : Refactorer `hotkeys.rs` (consts déplacées + `modes::trigger`)**

Remplacer le **contenu intégral** de `src-tauri/src/hotkeys.rs` par :

```rust
//! Raccourcis clavier globaux (jalon D, étendu en E5, F4 puis G4).
//!
//! Un raccourci **par mode** de capture (`screen`, `window`, `region`) — les
//! clés vivent dans `modes.rs`. L'enregistrement se fait **côté Rust** : aucune
//! capability JS requise et le raccourci est actif même en arrière-plan.

use std::collections::HashMap;
use std::sync::Mutex;

use tauri::{App, AppHandle, Manager};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};

use crate::modes;
use crate::settings::Settings;

/// Accélérateur actuellement enregistré **par mode**.
#[derive(Default)]
pub struct ActiveHotkeys(Mutex<HashMap<&'static str, String>>);

/// Enregistre les raccourcis au démarrage (écran + fenêtre + zone).
pub fn init(app: &App) -> tauri::Result<()> {
    app.manage(ActiveHotkeys::default());
    let settings = Settings::load_or_default(app.app_handle());
    apply(app.app_handle(), modes::SCREEN, &settings.hotkeys.screen);
    apply(app.app_handle(), modes::WINDOW, &settings.hotkeys.window);
    apply(app.app_handle(), modes::REGION, &settings.hotkeys.region);
    Ok(())
}

/// (Ré)enregistre le raccourci d'un mode donné.
///
/// Idempotent : si l'accélérateur est déjà actif pour ce mode, on ne fait rien.
/// Sinon on retire l'ancien **du même mode** avant d'installer le nouveau, pour
/// ne jamais laisser deux raccourcis actifs sur un même mode.
pub fn apply(app: &AppHandle, mode: &'static str, accelerator: &str) {
    let state = app.state::<ActiveHotkeys>();
    let mut map = state.0.lock().expect("verrou des raccourcis empoisonné");

    if map.get(mode).map(String::as_str) == Some(accelerator) {
        return;
    }

    let manager = app.global_shortcut();
    if let Some(old) = map.remove(mode) {
        if let Err(e) = manager.unregister(old.as_str()) {
            eprintln!("Ancien raccourci « {old} » non retiré : {e}");
        }
    }

    // Closure **inline** : c'est ce qui permet à Rust d'inférer le type de
    // `event`. Un raccourci déjà pris par une autre application ne doit pas
    // bloquer : on journalise et on continue (le réglage reste enregistré).
    match manager.on_shortcut(accelerator, move |app, _shortcut, event| {
        if event.state != ShortcutState::Pressed {
            return;
        }
        if let Err(e) = crate::modes::trigger(app, mode) {
            eprintln!("Action « {mode} » via raccourci impossible : {e}");
        }
    }) {
        Ok(()) => {
            map.insert(mode, accelerator.to_string());
        }
        Err(e) => eprintln!("Raccourci « {accelerator} » non enregistré : {e}"),
    }
}
```

- [ ] **Step 4 : Refactorer `tray.rs` (menu via `modes::trigger`)**

Dans `src-tauri/src/tray.rs`, remplacer :

```rust
    match id {
        ID_OPEN | ID_SETTINGS => focus_main(app),
        ID_SCREEN => {
            if let Err(e) = crate::commands::capture_screen_and_show(app) {
                eprintln!("Capture depuis le tray impossible : {e}");
            }
        }
        ID_WINDOW => {
            if let Err(e) = crate::overlay::show_window(app) {
                eprintln!("Ouverture du sélecteur depuis le tray impossible : {e}");
            }
        }
        ID_REGION => {
            if let Err(e) = crate::overlay::show_region(app) {
                eprintln!("Ouverture du sélecteur de zone depuis le tray impossible : {e}");
            }
        }
        ID_QUIT => app.exit(0),
        _ => {}
    }
}
```

par :

```rust
    match id {
        ID_OPEN | ID_SETTINGS => focus_main(app),
        ID_SCREEN => run_mode(app, crate::modes::SCREEN),
        ID_WINDOW => run_mode(app, crate::modes::WINDOW),
        ID_REGION => run_mode(app, crate::modes::REGION),
        ID_QUIT => app.exit(0),
        _ => {}
    }
}

/// Déclenche un mode de capture, en journalisant un éventuel échec.
fn run_mode(app: &AppHandle, mode: &str) {
    if let Err(e) = crate::modes::trigger(app, mode) {
        eprintln!("Capture « {mode} » depuis le tray impossible : {e}");
    }
}
```

- [ ] **Step 5 : Mettre à jour les constantes dans `commands.rs`**

Dans `src-tauri/src/commands.rs`, dans `set_settings`, remplacer :

```rust
    crate::hotkeys::apply(&app, crate::hotkeys::MODE_SCREEN, &settings.hotkeys.screen);
    crate::hotkeys::apply(&app, crate::hotkeys::MODE_WINDOW, &settings.hotkeys.window);
    crate::hotkeys::apply(&app, crate::hotkeys::MODE_REGION, &settings.hotkeys.region);
```

par :

```rust
    crate::hotkeys::apply(&app, crate::modes::SCREEN, &settings.hotkeys.screen);
    crate::hotkeys::apply(&app, crate::modes::WINDOW, &settings.hotkeys.window);
    crate::hotkeys::apply(&app, crate::modes::REGION, &settings.hotkeys.region);
```

- [ ] **Step 6 : Vérifier (Rust)**

Sous **WSL** :

```bash
cd /mnt/c/dev/10_ScreenCapt/SceenCapt_app/src-tauri
/mnt/c/Users/djodj/.cargo/bin/cargo.exe test
```

Attendu : `test result: ok. 27 passed` (26 + le test `modes`) et **aucun
`warning:`**.

- [ ] **Step 7 : Commit**

```bash
cd /mnt/c/dev/10_ScreenCapt/SceenCapt_app
git add src-tauri/src/modes.rs src-tauri/src/lib.rs src-tauri/src/hotkeys.rs \
        src-tauri/src/tray.rs src-tauri/src/commands.rs
git commit -m "refactor(floating-bar): source unique des modes (modes.rs)"
```

---

## Task 2 — Barre flottante côté Rust (fenêtre, géométrie, raccourci, commandes)

**Files :**
- Create: `src-tauri/src/floating.rs`
- Modify: `src-tauri/src/settings.rs`
- Modify: `src-tauri/src/hotkeys.rs`
- Modify: `src-tauri/src/commands.rs`
- Modify: `src-tauri/src/lib.rs`
- Modify: `src-tauri/tauri.conf.json`
- Modify: `src-tauri/capabilities/default.json`

- [ ] **Step 1 : Ajouter le réglage `floating_bar` (TDD)**

Dans `src-tauri/src/settings.rs`, remplacer la structure `Hotkeys` et son
`Default` :

```rust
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
```

par :

```rust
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
```

- [ ] **Step 2 : Écrire les tests de réglage**

Dans `src-tauri/src/settings.rs`, dans `mod tests`, remplacer le test
`default_hotkeys_are_distinct` :

```rust
    #[test]
    fn default_hotkeys_are_distinct() {
        let h = Hotkeys::default();
        assert_ne!(h.screen, h.window);
        assert_ne!(h.window, h.region);
    }
```

par :

```rust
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
```

- [ ] **Step 3 : Lancer les tests de réglage**

```bash
cd /mnt/c/dev/10_ScreenCapt/SceenCapt_app/src-tauri
/mnt/c/Users/djodj/.cargo/bin/cargo.exe test settings
```

Attendu : **PASS** (`default_hotkeys_are_distinct`,
`missing_floating_bar_hotkey_falls_back_to_default`, + les 2 existants).

- [ ] **Step 4 : Créer `src-tauri/src/floating.rs`**

Créer le fichier avec le contenu **intégral** ci-dessous (géométrie pure +
effets système, sur le modèle de `preview.rs`).

```rust
//! Barre flottante des modes (pill horizontale haut-centrée).
//!
//! Deux responsabilités **séparées**, comme `preview.rs` :
//! - [`placement`] : géométrie **pure** (coin haut-gauche pour un moniteur) ;
//! - [`show`] / [`hide`] / [`toggle`] : effets système (position, protection
//!   capture, focus).

use tauri::{AppHandle, Manager, PhysicalPosition};

use crate::capture::monitor;
use crate::error::{AppError, AppResult};

/// Label de la fenêtre Tauri (doit correspondre à `tauri.conf.json`).
pub const LABEL: &str = "floating-bar";

/// Marge (px) entre le haut du moniteur et la barre.
const TOP_MARGIN: i32 = 24;

/// Coin haut-gauche de la barre, en **pixels physiques**.
///
/// Centrage horizontal sur le moniteur, avec une marge depuis le haut. La
/// fonction est **pure** (testable sans WebView) ; `x` est borné pour rester
/// dans le moniteur si la barre dépassait un jour la largeur de l'écran
/// (`min().max()` garantit un intervalle valide, sinon `clamp` panique).
pub fn placement(monitor_x: i32, monitor_y: i32, monitor_width: i32, bar_width: i32) -> (i32, i32) {
    let min_x = monitor_x;
    let max_x = monitor_x + monitor_width - bar_width;
    let x = monitor_x + (monitor_width - bar_width) / 2;
    (
        x.clamp(min_x.min(max_x), max_x.max(min_x)),
        monitor_y + TOP_MARGIN,
    )
}

/// Affiche la barre, centrée sur le **moniteur du curseur**, et lui donne le
/// focus (pour capter `Échap`).
pub fn show(app: &AppHandle) -> AppResult<()> {
    let window = app
        .get_webview_window(LABEL)
        .ok_or_else(|| AppError::Message(format!("Fenêtre « {LABEL} » introuvable.")))?;

    let monitor = monitor::under_cursor()?;

    // Taille **physique** effective (les tailles déclarées sont logiques).
    let size = window
        .outer_size()
        .map_err(|e| AppError::Message(format!("outer_size : {e}")))?;

    let (x, y) = placement(monitor.x, monitor.y, monitor.width, size.width as i32);

    window
        .set_position(PhysicalPosition::new(x, y))
        .map_err(|e| AppError::Message(format!("set_position : {e}")))?;

    // La barre ne doit jamais apparaître dans une capture d'écran.
    let _ = window.set_content_protected(true);

    window
        .show()
        .map_err(|e| AppError::Message(format!("show {LABEL} : {e}")))?;
    window
        .set_focus()
        .map_err(|e| AppError::Message(format!("set_focus {LABEL} : {e}")))?;
    Ok(())
}

/// Masque la barre (Fermer, `Échap`, choix d'un mode, re-raccourci).
pub fn hide(app: &AppHandle) -> AppResult<()> {
    if let Some(window) = app.get_webview_window(LABEL) {
        window
            .hide()
            .map_err(|e| AppError::Message(format!("hide {LABEL} : {e}")))?;
    }
    Ok(())
}

/// Bascule : masque si la barre est visible, affiche sinon.
pub fn toggle(app: &AppHandle) -> AppResult<()> {
    let visible = app
        .get_webview_window(LABEL)
        .and_then(|w| w.is_visible().ok())
        .unwrap_or(false);

    if visible {
        hide(app)
    } else {
        show(app)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn centers_horizontally_on_a_1080p_monitor() {
        // 1920 × 1080, barre de 280 px → (1920 - 280) / 2 = 820.
        assert_eq!(placement(0, 0, 1920, 280), (820, 24));
    }

    #[test]
    fn respects_the_offset_of_a_secondary_monitor() {
        // Moniteur secondaire décalé : x = 1920, largeur 1280.
        // 1920 + (1280 - 280) / 2 = 1920 + 500 = 2420.
        assert_eq!(placement(1920, 0, 1280, 280), (2420, 24));
    }

    #[test]
    fn clamps_a_bar_wider_than_the_monitor() {
        // Barre plus large que l'écran : bornée à gauche du moniteur.
        assert_eq!(placement(0, 0, 200, 280), (0, 24));
    }
}
```

- [ ] **Step 5 : Déclarer le module dans `lib.rs`**

Dans `src-tauri/src/lib.rs`, remplacer :

```rust
mod events;
mod hotkeys;
```

par :

```rust
mod events;
mod floating;
mod hotkeys;
```

- [ ] **Step 6 : Enregistrer le raccourci « barre flottante » dans `hotkeys.rs`**

Dans `src-tauri/src/hotkeys.rs`, remplacer :

```rust
use crate::modes;
use crate::settings::Settings;

/// Accélérateur actuellement enregistré **par mode**.
#[derive(Default)]
pub struct ActiveHotkeys(Mutex<HashMap<&'static str, String>>);

/// Enregistre les raccourcis au démarrage (écran + fenêtre + zone).
pub fn init(app: &App) -> tauri::Result<()> {
    app.manage(ActiveHotkeys::default());
    let settings = Settings::load_or_default(app.app_handle());
    apply(app.app_handle(), modes::SCREEN, &settings.hotkeys.screen);
    apply(app.app_handle(), modes::WINDOW, &settings.hotkeys.window);
    apply(app.app_handle(), modes::REGION, &settings.hotkeys.region);
    Ok(())
}
```

par :

```rust
use crate::modes;
use crate::settings::Settings;

/// Mode **spécial** : bascule de la barre flottante. Ce n'est **pas** un mode de
/// capture — il n'est donc pas dans `modes.rs`.
pub const MODE_FLOATING_BAR: &str = "floating_bar";

/// Accélérateur actuellement enregistré **par mode**.
#[derive(Default)]
pub struct ActiveHotkeys(Mutex<HashMap<&'static str, String>>);

/// Enregistre les raccourcis au démarrage (écran + fenêtre + zone + barre).
pub fn init(app: &App) -> tauri::Result<()> {
    let handle = app.app_handle();
    app.manage(ActiveHotkeys::default());
    let settings = Settings::load_or_default(handle);
    apply(handle, modes::SCREEN, &settings.hotkeys.screen);
    apply(handle, modes::WINDOW, &settings.hotkeys.window);
    apply(handle, modes::REGION, &settings.hotkeys.region);
    apply(handle, MODE_FLOATING_BAR, &settings.hotkeys.floating_bar);
    Ok(())
}
```

Puis, dans le même fichier, remplacer :

```rust
    match manager.on_shortcut(accelerator, move |app, _shortcut, event| {
        if event.state != ShortcutState::Pressed {
            return;
        }
        if let Err(e) = crate::modes::trigger(app, mode) {
            eprintln!("Action « {mode} » via raccourci impossible : {e}");
        }
    }) {
```

par :

```rust
    match manager.on_shortcut(accelerator, move |app, _shortcut, event| {
        if event.state != ShortcutState::Pressed {
            return;
        }
        // La barre flottante est une **bascule** ; les autres modes sont des
        // captures (une seule source : `modes::trigger`).
        let result = if mode == MODE_FLOATING_BAR {
            crate::floating::toggle(app)
        } else {
            crate::modes::trigger(app, mode)
        };
        if let Err(e) = result {
            eprintln!("Action « {mode} » via raccourci impossible : {e}");
        }
    }) {
```

- [ ] **Step 7 : Ajouter les commandes dans `commands.rs`**

Dans `src-tauri/src/commands.rs`, **après** la commande `hide_preview`, ajouter :

```rust
/// Masque la barre flottante (bouton Fermer, touche `Échap`).
#[tauri::command]
pub fn hide_floating_bar(app: tauri::AppHandle) -> AppResult<()> {
    crate::floating::hide(&app)
}

/// Déclenche un mode depuis la barre flottante : **masque d'abord** la barre,
/// puis lance le flux (écran / fenêtre / zone).
///
/// Masquer avant est essentiel : la barre ne doit ni obstruer l'overlay ni
/// apparaître dans la capture. Un échec du déclenchement est journalisé sans
/// bloquer (l'erreur ne remonte pas au front).
#[tauri::command]
pub fn floating_bar_run(app: tauri::AppHandle, mode: String) -> AppResult<()> {
    crate::floating::hide(&app)?;

    if let Err(e) = crate::modes::trigger(&app, &mode) {
        eprintln!("Mode « {mode} » depuis la barre impossible : {e}");
    }
    Ok(())
}
```

- [ ] **Step 8 : Appliquer le raccourci de la barre dans `set_settings`**

Dans `src-tauri/src/commands.rs`, dans `set_settings`, remplacer :

```rust
    crate::hotkeys::apply(&app, crate::modes::REGION, &settings.hotkeys.region);

    Ok(())
```

par :

```rust
    crate::hotkeys::apply(&app, crate::modes::REGION, &settings.hotkeys.region);
    crate::hotkeys::apply(
        &app,
        crate::hotkeys::MODE_FLOATING_BAR,
        &settings.hotkeys.floating_bar,
    );

    Ok(())
```

- [ ] **Step 9 : Enregistrer les commandes dans `lib.rs`**

Dans `src-tauri/src/lib.rs`, dans `generate_handler!`, **après** la ligne
`commands::hide_preview,`, ajouter :

```rust
            commands::hide_floating_bar,
            commands::floating_bar_run,
```

- [ ] **Step 10 : Déclarer la fenêtre dans `tauri.conf.json`**

Dans `src-tauri/tauri.conf.json`, dans le tableau `app.windows`, **après** l'objet
de la fenêtre `"overlay"` (juste avant la `]` qui ferme `windows`), ajouter :

```json
      {
        "label": "floating-bar",
        "title": "Barre flottante",
        "width": 280,
        "height": 72,
        "resizable": false,
        "decorations": false,
        "transparent": true,
        "shadow": false,
        "alwaysOnTop": true,
        "skipTaskbar": true,
        "focus": false,
        "visible": false,
        "center": false
      }
```

> La fenêtre est **créée cachée au démarrage** (comme `preview`) : son front est
> prêt avant le premier affichage. `focus:false` au démarrage : le focus est
> demandé explicitement dans `floating::show`.

- [ ] **Step 11 : Autoriser la fenêtre dans `capabilities/default.json`**

Dans `src-tauri/capabilities/default.json`, remplacer :

```json
  "windows": ["main", "preview", "overlay"],
```

par :

```json
  "windows": ["main", "preview", "overlay", "floating-bar"],
```

- [ ] **Step 12 : Vérifier (Rust)**

Sous **WSL** :

```bash
cd /mnt/c/dev/10_ScreenCapt/SceenCapt_app/src-tauri
/mnt/c/Users/djodj/.cargo/bin/cargo.exe test
```

Attendu : `test result: ok. 31 passed` (27 + 3 `floating::placement` + 1
`settings::missing_floating_bar_hotkey_falls_back_to_default`) et **aucun
`warning:`**.

> La validation JSON de `tauri.conf.json` se fera au prochain `tauri dev`
> (Windows), étape Task 4.

- [ ] **Step 13 : Commit**

```bash
cd /mnt/c/dev/10_ScreenCapt/SceenCapt_app
git add src-tauri/src/floating.rs src-tauri/src/settings.rs src-tauri/src/hotkeys.rs \
        src-tauri/src/commands.rs src-tauri/src/lib.rs \
        src-tauri/tauri.conf.json src-tauri/capabilities/default.json
git commit -m "feat(floating-bar): module floating + raccourci + commandes + fenêtre"
```

---

## Task 3 — Barre flottante côté frontend (pill, routage, contrats, Préférences)

**Files :**
- Modify: `src/lib/tauri.ts`
- Create: `src/windows/FloatingBarWindow.tsx`
- Modify: `src/main.tsx`
- Modify: `src/index.css`
- Modify: `src/views/PreferencesView.tsx`

- [ ] **Step 1 : Étendre les contrats dans `src/lib/tauri.ts`**

Dans `src/lib/tauri.ts`, remplacer l'interface `Hotkeys` :

```ts
/** Raccourcis globaux par mode (format accélérateur Tauri). */
export interface Hotkeys {
  screen: string;
  window: string;
  region: string;
}
```

par :

```ts
/** Raccourcis globaux par mode (format accélérateur Tauri). */
export interface Hotkeys {
  screen: string;
  window: string;
  region: string;
  /** Raccourci de bascule de la barre flottante. */
  floating_bar: string;
}
```

Puis, **à la fin du fichier** (après `confirmRegion`), ajouter :

```ts
/** Modes proposés par la barre flottante (miroir des clés `modes.rs`). */
export type FloatingBarMode = "screen" | "window" | "region";

/** Masque la barre flottante (bouton Fermer, touche Échap). */
export function hideFloatingBar(): Promise<void> {
  return invoke<void>("hide_floating_bar");
}

/** Masque la barre **puis** déclenche le mode demandé. */
export function floatingBarRun(mode: FloatingBarMode): Promise<void> {
  return invoke<void>("floating_bar_run", { mode });
}
```

- [ ] **Step 2 : Créer `src/windows/FloatingBarWindow.tsx`**

Créer le fichier avec le contenu **intégral** ci-dessous.

```tsx
// Barre flottante des modes : accès rapide par raccourci global.
// Pill horizontale (verre sombre). Chaque bouton masque la barre **puis**
// déclenche un mode ; « Fermer » et « Échap » masquent la barre.
import { useCallback, useEffect, type ReactNode } from "react";
import {
  floatingBarRun,
  hideFloatingBar,
  type FloatingBarMode,
} from "../lib/tauri";

/** Icône « Écran » (un moniteur). */
function ScreenIcon() {
  return (
    <svg
      viewBox="0 0 20 20"
      aria-hidden
      className="h-4 w-4"
      fill="none"
      stroke="currentColor"
      strokeWidth={1.5}
      strokeLinecap="round"
      strokeLinejoin="round"
    >
      <rect x="2.5" y="3.5" width="15" height="10" rx="1.5" />
      <line x1="7" y1="16.5" x2="13" y2="16.5" />
    </svg>
  );
}

/** Icône « Fenêtre ». */
function WindowIcon() {
  return (
    <svg
      viewBox="0 0 20 20"
      aria-hidden
      className="h-4 w-4"
      fill="none"
      stroke="currentColor"
      strokeWidth={1.5}
      strokeLinecap="round"
      strokeLinejoin="round"
    >
      <rect x="3" y="4" width="14" height="12" rx="1.5" />
      <line x1="3" y1="8" x2="17" y2="8" />
    </svg>
  );
}

/** Icône « Zone » (recadrage). */
function ZoneIcon() {
  return (
    <svg
      viewBox="0 0 20 20"
      aria-hidden
      className="h-4 w-4"
      fill="none"
      stroke="currentColor"
      strokeWidth={1.5}
      strokeLinecap="round"
      strokeLinejoin="round"
    >
      <path d="M7 2.5v10.5h10.5" />
      <path d="M2.5 7h10.5v10.5" />
    </svg>
  );
}

/** Icône « Fermer ». */
function CloseIcon() {
  return (
    <svg
      viewBox="0 0 20 20"
      aria-hidden
      className="h-4 w-4"
      fill="none"
      stroke="currentColor"
      strokeWidth={1.5}
      strokeLinecap="round"
      strokeLinejoin="round"
    >
      <line x1="6" y1="6" x2="14" y2="14" />
      <line x1="14" y1="6" x2="6" y2="14" />
    </svg>
  );
}

/** Une entrée de la barre. */
const MODES: { mode: FloatingBarMode; label: string; icon: ReactNode }[] = [
  { mode: "screen", label: "Écran", icon: <ScreenIcon /> },
  { mode: "window", label: "Fenêtre", icon: <WindowIcon /> },
  { mode: "region", label: "Zone", icon: <ZoneIcon /> },
];

const modeButtonClass =
  "flex flex-col items-center gap-0.5 whitespace-nowrap rounded-full px-2.5 py-1 text-[11px] leading-none text-muted transition hover:bg-white/10 hover:text-ink active:scale-[0.97]";

function FloatingBarWindow() {
  const run = useCallback((mode: FloatingBarMode) => {
    // Le backend masque la barre avant de lancer le flux : « fire and forget ».
    void floatingBarRun(mode);
  }, []);

  const close = useCallback(() => {
    void hideFloatingBar();
  }, []);

  // `Échap` ferme la barre.
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") close();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [close]);

  return (
    <div className="flex h-full w-full items-center justify-center bg-transparent p-1">
      <div className="flex items-center gap-1 rounded-full border border-white/15 bg-[rgba(20,23,31,0.92)] px-1.5 py-1 shadow-[0_12px_40px_rgba(0,0,0,0.55)] backdrop-blur-[18px]">
        {MODES.map((m) => (
          <button
            key={m.mode}
            type="button"
            title={m.label}
            onClick={() => run(m.mode)}
            className={modeButtonClass}
          >
            {m.icon}
            <span>{m.label}</span>
          </button>
        ))}

        <span className="mx-0.5 h-7 w-px bg-white/15" aria-hidden />

        <button
          type="button"
          title="Fermer (Échap)"
          onClick={close}
          className="rounded-full px-2 py-1.5 text-muted transition hover:bg-white/10 hover:text-ink active:scale-[0.97]"
        >
          <CloseIcon />
        </button>
      </div>
    </div>
  );
}

export default FloatingBarWindow;
```

- [ ] **Step 3 : Router le label dans `src/main.tsx`**

Dans `src/main.tsx`, remplacer :

```tsx
import MainWindow from "./windows/MainWindow";
import OverlayWindow from "./windows/OverlayWindow";
import PreviewWindow from "./windows/PreviewWindow";
```

par :

```tsx
import FloatingBarWindow from "./windows/FloatingBarWindow";
import MainWindow from "./windows/MainWindow";
import OverlayWindow from "./windows/OverlayWindow";
import PreviewWindow from "./windows/PreviewWindow";
```

Puis remplacer :

```tsx
if (label === "overlay") {
  document.documentElement.classList.add("window-overlay");
}
```

par :

```tsx
if (label === "overlay") {
  document.documentElement.classList.add("window-overlay");
}
if (label === "floating-bar") {
  document.documentElement.classList.add("window-floating-bar");
}
```

Puis remplacer :

```tsx
    {label === "preview" ? (
      <PreviewWindow />
    ) : label === "overlay" ? (
      <OverlayWindow />
    ) : (
      <MainWindow />
    )}
```

par :

```tsx
    {label === "preview" ? (
      <PreviewWindow />
    ) : label === "overlay" ? (
      <OverlayWindow />
    ) : label === "floating-bar" ? (
      <FloatingBarWindow />
    ) : (
      <MainWindow />
    )}
```

- [ ] **Step 4 : Ajouter la classe CSS dans `src/index.css`**

Dans `src/index.css`, **après** le bloc `.window-overlay`, ajouter :

```css
/* Barre flottante : fond transparent (la pill porte son propre verre). */
.window-floating-bar,
.window-floating-bar body {
  background: transparent;
  overflow: hidden;
}
```

- [ ] **Step 5 : Ajouter le champ dans `src/views/PreferencesView.tsx`**

Dans `src/views/PreferencesView.tsx`, **après** le `Field` « Raccourci — Zone »
(juste avant la `</div>` qui ferme le panneau), ajouter :

```tsx
        <Field label="Raccourci — Barre flottante" hint="appliqué immédiatement">
          <input
            className={inputClass}
            value={draft.hotkeys.floating_bar}
            onChange={(e) => patchHotkey("floating_bar", e.target.value)}
            spellCheck={false}
          />
        </Field>
```

- [ ] **Step 6 : Vérifier (TypeScript)**

Sous **WSL** :

```bash
cd /mnt/c/dev/10_ScreenCapt/SceenCapt_app
npx tsc --noEmit
```

Attendu : **aucune sortie** (succès).

- [ ] **Step 7 : Commit**

```bash
cd /mnt/c/dev/10_ScreenCapt/SceenCapt_app
git add src/lib/tauri.ts src/windows/FloatingBarWindow.tsx src/main.tsx \
        src/index.css src/views/PreferencesView.tsx
git commit -m "feat(floating-bar): pill React + routage + contrats + Préférences"
```

---

## Task 4 — Vérification Windows + rédaction de la PR

**Files :** aucun (vérification + PR).

- [ ] **Step 1 : Vérifier le comportement (Windows)**

Sous **Windows (PowerShell)** :

```powershell
cd C:\dev\10_ScreenCapt\SceenCapt_app
npm run tauri dev
```

1. `Ctrl+Shift+B` → la barre apparaît **haut-centrée** sur le moniteur du
   curseur.
2. Re-`Ctrl+Shift+B` → la barre **disparaît** (bascule).
3. Clic « Écran » → la barre disparaît **et** l'aperçu apparaît ; l'image **ne
   contient pas** la barre.
4. Clic « Zone », puis re-ouvrir et « Fenêtre » → même schéma (barre absente de
   l'overlay).
5. `Échap` et « Fermer » → masquent la barre.
6. Sur un **2ᵉ moniteur** (DPI différent), la barre s'affiche bien centrée.
7. **Préférences** : modifier le raccourci « Barre flottante », enregistrer,
   rouvrir le raccourci (ou redémarrer), vérifier qu'il est appliqué.

Build de production :

```powershell
npm run build
```

Attendu : `tsc` silencieux + `vite build` → `dist/` (`✓ built in …`).

- [ ] **Step 2 : Rédiger le corps de la PR**

Écrire `docs/superpowers/plans/2026-12-01-screencapt-floating-bar.md` reste la
référence ; rédiger le corps de PR dans un fichier temporaire :

```bash
cat > /tmp/opencode/pr-floating-bar.md <<'EOF'
## Objet

Barre flottante des modes : accès rapide **Écran · Fenêtre · Zone** par un
raccourci global, masquée après choix.

## Contenu

- **Fenêtre Tauri** `floating-bar` (options de `preview` + protection capture).
- **`modes.rs`** : source unique des modes (raccourcis, tray, barre).
- **`floating.rs`** : géométrie pure (`placement`) + `show`/`hide`/`toggle`.
- **Raccourci global** `floating_bar` (défaut `Ctrl+Shift+B`), `serde(default)`
  → aucun `settings.json` à migrer.
- **Commandes** `hide_floating_bar`, `floating_bar_run`.
- **Front** : `FloatingBarWindow.tsx`, routage, CSS, contrats TS, Préférences.

## Vérification

- `cargo test` : 31 passed, 0 warning.
- `npx tsc --noEmit` : silencieux.
- Manuel Windows : bascule, masquage après choix, barre absente des captures,
  multi-écrans, raccourci configurable. `npm run build` OK.

## Hors périmètre

Bouton « Différé » (SP1.5), repositionnement, animations.

Spec : `docs/superpowers/specs/2026-12-01-screencapt-floating-bar-design.md`.
Plan : `docs/superpowers/plans/2026-12-01-screencapt-floating-bar.md`.
EOF
```

- [ ] **Step 3 : PR vers `main` (après accord utilisateur)**

```bash
cd /mnt/c/dev/10_ScreenCapt/SceenCapt_app
git push -u origin feat/floating-bar
gh pr create --base main --head feat/floating-bar \
  --title "feat: barre flottante des modes" \
  --body-file /tmp/opencode/pr-floating-bar.md
```

---

## Auto-revue du plan

- **Couverture de la spec :**
  - §3.1 fenêtre `floating-bar` → Task 2 (step 10) ; §3.7 capability → Task 2
    (step 11).
  - §3.2 `floating.rs` (`placement` + `show`/`hide`/`toggle`) → Task 2 (step 4).
  - §3.3 `modes.rs` (source unique + déclenchement partagé) → Task 1 (steps 1-5).
  - §3.4 commandes `hide_floating_bar` / `floating_bar_run` → Task 2 (step 7).
  - §3.5 raccourci `floating_bar` + `serde(default)` → Task 2 (steps 1-3, 6, 8).
  - §3.6 frontend (route, composant, CSS, contrats) → Task 3.
  - §4 flux / §5 positionnement → Task 2 (`show` + `placement`) ; §6
    Préférences → Task 3 (step 5).
  - §7 cas limites → couverts par `toggle`, masquage avant déclenchement,
    `serde(default)`, `set_content_protected` ; §8 tests → Tasks 1-2 ; §9 hors
    périmètre → non implémenté (assumé).
- **Écarts vs spec (assumés, mineurs) :**
  - Largeur de fenêtre **280 px** (au lieu de 260) pour éviter tout rognage des
    libellés ; `placement` ne prend que la **largeur** de la barre (la hauteur
    n'influe pas sur un centrage haut).
  - Le message d'erreur de raccourci devient générique (`Action « mode »`) car il
    gère aussi la bascule de la barre.
- **Cohérence des types/identifiants :** `modes::{SCREEN,WINDOW,REGION}` utilisés
  partout (hotkeys, tray, commands) ; `hotkeys::MODE_FLOATING_BAR` distinct ;
  `floating::{LABEL,placement,show,hide,toggle}` cohérents entre tasks 2 et 3 ;
  côté TS `Hotkeys.floating_bar` + `FloatingBarMode` = `"screen" | "window" |
  "region"` = clés `modes.rs` = valeurs passées à `floating_bar_run`.
- **Pas de placeholder :** chaque étape qui modifie du code fournit le code
  exact ; commandes et sorties attendues fournies.
- **Zéro warning / zéro dead code :** Task 1 branche `modes::trigger` sur les
  raccourcis et le tray dès sa création ; Task 2 livre `floating.rs` **et** ses
  usages (raccourci + commandes) dans la même tâche. Aucun élément public ne
  reste inutilisé.
