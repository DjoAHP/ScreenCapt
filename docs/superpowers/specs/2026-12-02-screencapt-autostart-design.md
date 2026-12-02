# ScreenCapt — SP1 · Démarrage automatique avec Windows — Spécification

> Statut : **conception validée** (à implémenter après plan détaillé et accord).
> Dépend de : jalons B1 (réglages), B2 (tray), B3 (instance unique).
> Dernière mise à jour : 2026-12-02.

---

## 1. Objectif

Livrer le **démarrage automatique avec Windows**, annoncé dans SP1 et dans les
notes de release v0.2.0 mais **non implémenté** à ce jour.

L'utilisateur peut cocher une case dans les **Préférences** : ScreenCapt est
alors inscrit dans les programmes lancés à l'ouverture de session. Au démarrage
automatique, l'application se lance **cachée dans la zone de notification**
(tray), prête à répondre aux raccourcis globaux, **sans afficher** la fenêtre
principale.

---

## 2. Décisions cadrées (accord utilisateur)

| Sujet | Décision |
|---|---|
| Comportement au démarrage auto | **Caché dans le tray** : la fenêtre principale ne s'affiche pas ; l'app vit dans la zone de notification. |
| État par défaut | **Désactivé** : aucune écriture dans le registre tant que l'utilisateur n'a pas agi. |
| Approche technique | **`tauri-plugin-autostart` officiel, piloté côté Rust** (comme les raccourcis globaux). Aucun paquet npm, aucune permission JS. |
| Source de vérité | Le champ `autostart` de `settings.json`. Le registre Windows en est le **reflet** ; il est ré-appliqué au démarrage (auto-réparation). |

---

## 3. Modèle de données

`Settings` (`src-tauri/src/settings.rs`) gagne un champ :

```rust
pub struct Settings {
    pub save_dir: String,
    pub format: ExportFormat,
    pub hotkeys: Hotkeys,
    /// Inscrit l'application dans les programmes lancés à l'ouverture de session.
    /// `serde(default)` → un `settings.json` ancien (sans le champ) vaut `false`.
    #[serde(default)]
    pub autostart: bool,
}
```

- Pas de **migration** : même pattern que `Hotkeys::floating_bar` (valeur par
  défaut à la désérialisation).
- `Settings::defaults(app)` renvoie `autostart: false`.
- Miroir TypeScript (`src/lib/tauri.ts`) : `autostart: boolean` dans l'interface
  `Settings`.

---

## 4. Backend Rust

### 4.1 Dépendance

`src-tauri/Cargo.toml` : `tauri-plugin-autostart = "2"`.

> ⚠️ Le plugin exige **Rust ≥ 1.94**. À vérifier sous Windows avant build
> (`rustc --version`), sinon `rustup update stable`.

### 4.2 Enregistrement du plugin

Dans `lib.rs`, le plugin est enregistré **avant `setup`** (à la suite des autres,
`single-instance` devant rester premier), en déclarant l'argument de démarrage :

```rust
tauri_plugin_autostart::Builder::new()
    .arg(crate::autostart::ARG)
    .build()
```

Cet argument (`--autostart`) est accollé à l'exécutable dans l'entrée de
démarrage Windows, ce qui permet de **distinguer** un lancement automatique d'un
lancement manuel.

### 4.3 Module `autostart.rs` (nouveau, léger)

```rust
//! Démarrage automatique avec Windows (SP1).

use crate::error::{AppError, AppResult};
use tauri_plugin_autostart::ManagerExt;

/// Argument ajouté par le plugin à l'exécutable inscrit au démarrage.
pub const ARG: &str = "--autostart";

/// Indique si `--autostart` figure parmi les arguments (fonction pure, testable).
fn parse_arg(args: impl Iterator<Item = String>) -> bool {
    args.into_iter().any(|a| a == ARG)
}

/// Vrai si l'application a été lancée par Windows (et non manuellement).
pub fn launched_at_startup() -> bool {
    parse_arg(std::env::args())
}

/// Inscrit (`true`) ou retire (`false`) l'app des programmes de démarrage.
pub fn apply(app: &tauri::AppHandle, enabled: bool) -> AppResult<()> {
    let manager = app.autolaunch();
    let result = if enabled { manager.enable() } else { manager.disable() };
    result.map_err(|e| AppError::Message(format!("Démarrage automatique : {e}")))
}
```

### 4.4 Application des réglages

- `commands.rs::set_settings` : après `settings::save`, appeler
  `crate::autostart::apply(&app, settings.autostart)?`
  (même logique que l'application à chaud des raccourcis).
- `lib.rs::setup` : **auto-réparation** → ré-appliquer l'état voulu au registre
  à chaque démarrage :

  ```rust
  let settings = crate::settings::Settings::load_or_default(app.handle());
  let _ = crate::autostart::apply(app.handle(), settings.autostart);
  ```

  Un échec **ne bloque jamais** le lancement (au pire, le registre diverge ;
  l'utilisateur peut re-cocher la case).

---

## 5. Démarrage caché

La fenêtre `main` passe en `"visible": false` dans `tauri.conf.json`. Dans
`setup`, elle est **affichée seulement** si le lancement n'est pas automatique :

```rust
if let Some(window) = app.get_webview_window("main") {
    // ... titre, icône, protection de contenu ...
    if !crate::autostart::launched_at_startup() {
        window.show()?;
    }
}
```

Flux résultant :

```
Ouverture de session Windows
  → exe lancée avec "--autostart"
      → setup : launched_at_startup() == true
      → la fenêtre principale reste cachée, le tray est actif
Lancement manuel (icône / exe sans argument)
  → setup : show() → fenêtre principale affichée (comportement actuel)
```

Aucune régression : `visible: false` + `show()` dans `setup` reproduit le
comportement actuel du lancement manuel, sans flash visuel.

---

## 6. Front — Préférences

Dans la carte de réglages de `PreferencesView.tsx`, ajouter une **case à
cocher** en tête de liste :

- Libellé : « **Lancer ScreenCapt au démarrage de Windows** ».
- Indice : « démarre dans la zone de notification ».
- Liée à `draft.autostart` : `patch({ autostart: e.target.checked })`.
- Enregistrée par le bouton **Enregistrer** existant (pas d'effet immédiat :
  c'est `set_settings` qui applique le registre).
- Style sombre cohérent (case accent cyan), aligné sur le composant `Field`.

---

## 7. Erreurs & tests

- Toute erreur du plugin est convertie en `AppError::Message` et remontée par
  `set_settings` → affichée dans le champ `error` des Préférences.
- **Tests Rust unitaires** (sans registre) :
  - `parse_arg` détecte `--autostart` présent / absent (TDD) ;
  - un JSON de `Settings` **sans** `autostart` se désérialise avec `false` ;
  - round-trip JSON avec `autostart: true`.
- **Tests manuels Windows** (utilisateur) :
  1. Cocher → Enregistrer → l'entrée de démarrage apparaît
     (`HKCU\Software\Microsoft\Windows\CurrentVersion\Run`) ;
  2. Fermer la session puis la rouvrir → l'app est dans le tray, **sans**
     fenêtre principale ;
  3. Décocher → Enregistrer → l'entrée disparaît ;
  4. Lancement manuel → la fenêtre principale s'affiche normalement.

---

## 8. Hors périmètre

- Option « démarrer la fenêtre réduite » distincte (le démarrage auto est déjà
  caché).
- Choix de la méthode Windows (registre vs tâche planifiée) : laissé au plugin.
- Configuration de l'auto-démarrage pour les builds installés vs portables :
  comportement identique, l'entrée pointe vers l'exécutable courant.

---

## 9. Prérequis & risques

- **Rust ≥ 1.94** (exigence du plugin).
- **Build/test Windows obligatoire** : WSL ne peut ni compiler les binaires
  natifs ni écrire dans le registre Windows.
- Le nom de l'entrée de registre est dérivé du nom d'application
  (`productName` → `ScreenCapt`).
