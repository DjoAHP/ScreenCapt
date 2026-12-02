# Démarrage automatique avec Windows — Plan d'implémentation

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Permettre à ScreenCapt de s'inscrire au démarrage de Windows (case dans les Préférences, désactivée par défaut) et, dans ce cas, démarrer caché dans la zone de notification.

**Architecture:** Plugin officiel `tauri-plugin-autostart` piloté **côté Rust** (aucun npm, aucune permission JS). Un champ `autostart: bool` dans `Settings` est la source de vérité ; il est appliqué au registre par `set_settings` et ré-appliqué au démarrage (auto-réparation). Le plugin accole l'argument `--autostart` à l'exécutable inscrit ; `setup` détecte cet argument et n'affiche pas la fenêtre principale.

**Tech Stack:** Rust (`tauri-plugin-autostart` v2), Tauri 2, React/TypeScript, Tailwind CSS v4.

> ⚠️ **Environnement** — Le code s'édite sous **WSL**, mais tout ce qui touche **Rust** (Cargo, tests, build) et le **registre Windows** s'exécute sous **Windows (PowerShell)**. WSL ne peut ni compiler les binaires natifs ni écrire dans le registre. Les commandes `cargo …` ci-dessous sont à lancer **sous Windows**, à la racine `C:\dev\10_ScreenCapt\SceenCapt_app`. Le front (`npx tsc --noEmit`) tourne sous WSL.
>
> ⚠️ **Prérequis** — `tauri-plugin-autostart` exige **Rust ≥ 1.94**. Vérifier avec `rustc --version` ; sinon `rustup update stable`.

---

## Structure des fichiers

| Fichier | Responsabilité | Action |
|---|---|---|
| `src-tauri/src/settings.rs` | Champ `autostart` persisté + tests | Modifier |
| `src-tauri/Cargo.toml` | Dépendance `tauri-plugin-autostart` | Modifier |
| `src-tauri/src/autostart.rs` | Argument de lancement, détection, application au registre | **Créer** |
| `src-tauri/src/lib.rs` | Déclarer le module, enregistrer le plugin, démarrer caché | Modifier |
| `src-tauri/src/commands.rs` | Appliquer l'auto-démarrage à l'enregistrement des réglages | Modifier |
| `src-tauri/tauri.conf.json` | Fenêtre `main` invisible par défaut | Modifier |
| `src/lib/tauri.ts` | Miroir TypeScript de `Settings` | Modifier |
| `src/views/PreferencesView.tsx` | Case à cocher « Lancer au démarrage » | Modifier |

---

## Task 1 : Champ `autostart` dans `Settings` (TDD)

**Files:**
- Modify: `src-tauri/src/settings.rs` (struct `Settings` ~l.66-75, `Settings::defaults` ~l.88-92, module `tests` ~l.136-178)

- [ ] **Step 1 : Écrire les tests qui échouent**

Dans le module `tests` de `src-tauri/src/settings.rs`, ajouter ces deux tests **et** mettre à jour le test existant `settings_survive_a_json_roundtrip` pour inclure le nouveau champ (sinon il ne compile plus) :

```rust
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
            save_dir: "C:\\x".into(),
            format: ExportFormat::Png,
            hotkeys: Hotkeys::default(),
            autostart: true,
        };
        let json = serde_json::to_string(&original).unwrap();
        let parsed: Settings = serde_json::from_str(&json).unwrap();
        assert!(parsed.autostart);
    }
```

Et remplacer le corps de `settings_survive_a_json_roundtrip` :

```rust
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
```

- [ ] **Step 2 : Vérifier que les tests échouent**

Sous Windows :
```powershell
cargo test --manifest-path src-tauri/Cargo.toml settings
```
Attendu : **échec de compilation** — `no field 'autostart' on type 'Settings'` / `missing field 'autostart'`.

- [ ] **Step 3 : Ajouter le champ**

Dans `src-tauri/src/settings.rs`, struct `Settings`, après `pub hotkeys: Hotkeys,` :

```rust
    /// Inscrit l'application dans les programmes lancés à l'ouverture de
    /// session Windows. `serde(default)` → un `settings.json` ancien (écrit
    /// avant l'ajout du champ) se relit avec `false`, sans migration.
    #[serde(default)]
    pub autostart: bool,
```

Puis dans `Settings::defaults`, ajouter le champ :

```rust
        Self {
            save_dir,
            format: ExportFormat::default(),
            hotkeys: Hotkeys::default(),
            autostart: false,
        }
```

- [ ] **Step 4 : Vérifier que les tests passent**

```powershell
cargo test --manifest-path src-tauri/Cargo.toml settings
```
Attendu : tous les tests `settings::tests::*` **passent** (dont `missing_autostart_falls_back_to_false` et `settings_roundtrip_preserves_autostart`).

- [ ] **Step 5 : Commit**

```bash
git add src-tauri/src/settings.rs
git commit -m "feat(settings): champ autostart persisté (défaut: false)"
```

---

## Task 2 : Dépendance + module `autostart.rs` (TDD sur `parse_arg`)

**Files:**
- Modify: `src-tauri/Cargo.toml` (dépendances ~l.19-35)
- Create: `src-tauri/src/autostart.rs`
- Modify: `src-tauri/src/lib.rs` (déclarations `mod` ~l.7-22)

- [ ] **Step 1 : Ajouter la dépendance**

Dans `src-tauri/Cargo.toml`, après la ligne `tauri-plugin-global-shortcut = "2"` :

```toml
# Démarrage automatique avec Windows : inscrit l'exécutable dans les programmes
# lancés à l'ouverture de session (registre HKCU). Piloté côté Rust.
tauri-plugin-autostart = "2"
```

- [ ] **Step 2 : Créer le module avec une implémentation-stub et les tests**

Créer `src-tauri/src/autostart.rs` :

```rust
//! Démarrage automatique avec Windows (SP1).
//!
//! Le plugin officiel `tauri-plugin-autostart` gère l'inscription dans les
//! programmes lancés à l'ouverture de session. Ce module fournit l'argument de
//! lancement (`--autostart`, ajouté par le plugin à l'exécutable inscrit), la
//! détection de ce lancement (pour rester caché) et une application idempotente
//! de l'état voulu au registre.

use crate::error::{AppError, AppResult};
use tauri_plugin_autostart::ManagerExt;

/// Argument ajouté par le plugin à l'exécutable inscrit au démarrage.
pub const ARG: &str = "--autostart";

/// Indique si `ARG` figure parmi les arguments (fonction pure, testable).
fn parse_arg(args: impl Iterator<Item = String>) -> bool {
    let _ = args;
    false // STUB — remplacé au Step 4
}

/// Vrai si l'application a été lancée par Windows (et non manuellement).
pub fn launched_at_startup() -> bool {
    parse_arg(std::env::args())
}

/// Inscrit (`true`) ou retire (`false`) l'application des programmes lancés à
/// l'ouverture de session. Idempotent.
pub fn apply(app: &tauri::AppHandle, enabled: bool) -> AppResult<()> {
    let manager = app.autolaunch();
    let result = if enabled {
        manager.enable()
    } else {
        manager.disable()
    };
    result.map_err(|e| AppError::Message(format!("Démarrage automatique : {e}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_autostart_argument() {
        let args = vec!["screencapt.exe".to_string(), ARG.to_string()];
        assert!(parse_arg(args.into_iter()));
    }

    #[test]
    fn ignores_other_arguments() {
        let args = vec!["screencapt.exe".to_string(), "--other".to_string()];
        assert!(!parse_arg(args.into_iter()));
    }

    #[test]
    fn detects_argument_in_any_position() {
        let args = vec![ARG.to_string(), "x".to_string(), "y".to_string()];
        assert!(parse_arg(args.into_iter()));
    }
}
```

- [ ] **Step 3 : Déclarer le module dans `lib.rs`**

Dans `src-tauri/src/lib.rs`, ajouter à la liste des `mod` (ordre alphabétique, après `mod capture;`) :

```rust
mod autostart;
```

- [ ] **Step 4 : Vérifier que les tests échouent**

```powershell
cargo test --manifest-path src-tauri/Cargo.toml autostart
```
Attendu : `detects_autostart_argument` **échoue** (`assertion failed`), `detects_argument_in_any_position` **échoue** ; `ignores_other_arguments` passe.

- [ ] **Step 5 : Implémenter `parse_arg`**

Remplacer le corps du stub :

```rust
/// Indique si `ARG` figure parmi les arguments (fonction pure, testable).
fn parse_arg(args: impl Iterator<Item = String>) -> bool {
    args.into_iter().any(|a| a == ARG)
}
```

- [ ] **Step 6 : Vérifier que les tests passent**

```powershell
cargo test --manifest-path src-tauri/Cargo.toml autostart
```
Attendu : les 3 tests `autostart::tests::*` **passent**.

> Des avertissements `dead_code` sur `launched_at_startup` / `apply` peuvent apparaître : ces fonctions sont branchées aux tâches suivantes.

- [ ] **Step 7 : Commit**

```bash
git add src-tauri/Cargo.toml src-tauri/src/autostart.rs src-tauri/src/lib.rs src-tauri/Cargo.lock
git commit -m "feat(autostart): module de démarrage automatique (détection + application)"
```

---

## Task 3 : Enregistrer le plugin dans `lib.rs`

**Files:**
- Modify: `src-tauri/src/lib.rs` (chaîne `.plugin(...)` ~l.50-52)

- [ ] **Step 1 : Ajouter le plugin**

Dans `src-tauri/src/lib.rs`, dans le chaînage du `Builder`, après `.plugin(tauri_plugin_opener::init())` :

```rust
        // Démarrage automatique : l'argument `--autostart` est accollé à
        // l'exécutable inscrit au démarrage, pour distinguer ce lancement.
        .plugin(
            tauri_plugin_autostart::Builder::new()
                .arg(crate::autostart::ARG)
                .build(),
        )
```

> `tauri-plugin-single-instance` doit rester le **premier** plugin : ne pas déplacer les autres.

- [ ] **Step 2 : Vérifier la compilation**

```powershell
cargo check --manifest-path src-tauri/Cargo.toml
```
Attendu : compilation **sans erreur** (avertissements `dead_code` éventuels sur `launched_at_startup` / `apply`).

- [ ] **Step 3 : Commit**

```bash
git add src-tauri/src/lib.rs
git commit -m "feat(autostart): enregistrer tauri-plugin-autostart (arg --autostart)"
```

---

## Task 4 : Appliquer l'auto-démarrage (enregistrement + auto-réparation)

**Files:**
- Modify: `src-tauri/src/commands.rs` (`set_settings` ~l.129-156)
- Modify: `src-tauri/src/lib.rs` (`setup` ~l.77-80)

- [ ] **Step 1 : Appliquer dans `set_settings`**

Dans `src-tauri/src/commands.rs`, dans la fonction `set_settings`, après le bloc `crate::hotkeys::apply(...)` de `floating_bar` et avant `Ok(())` :

```rust
    // Inscrit ou retire l'application des programmes de démarrage Windows.
    // Idempotent : applique l'état voulu par les réglages.
    crate::autostart::apply(&app, settings.autostart)?;

    Ok(())
```

- [ ] **Step 2 : Auto-réparation dans `setup`**

Dans `src-tauri/src/lib.rs`, dans `setup`, juste après le bloc qui autorise le dossier (`allow_directory`) — qui utilise déjà `settings` :

```rust
            // Auto-réparation : ré-aligne le registre sur l'état voulu à chaque
            // démarrage. Un échec (droits, etc.) ne bloque jamais le lancement.
            let _ = crate::autostart::apply(app.handle(), settings.autostart);
```

- [ ] **Step 3 : Vérifier la compilation**

```powershell
cargo check --manifest-path src-tauri/Cargo.toml
```
Attendu : compilation **sans erreur** ni avertissement `dead_code` sur `apply`.

- [ ] **Step 4 : Commit**

```bash
git add src-tauri/src/commands.rs src-tauri/src/lib.rs
git commit -m "feat(autostart): appliquer l'état au registre (set_settings + setup)"
```

---

## Task 5 : Démarrer caché dans le tray

**Files:**
- Modify: `src-tauri/tauri.conf.json` (fenêtre `main` ~l.13-22)
- Modify: `src-tauri/src/lib.rs` (bloc fenêtre `main` dans `setup` ~l.55-68)

- [ ] **Step 1 : Rendre la fenêtre `main` invisible par défaut**

Dans `src-tauri/tauri.conf.json`, fenêtre de `label` `"main"`, ajouter `"visible": false` :

```json
      {
        "label": "main",
        "title": "ScreenCapt",
        "width": 900,
        "height": 640,
        "minWidth": 720,
        "minHeight": 520,
        "center": true,
        "visible": false
      },
```

- [ ] **Step 2 : Afficher la fenêtre sauf en lancement automatique**

Dans `src-tauri/src/lib.rs`, dans `setup`, à la fin du bloc `if let Some(window) = app.get_webview_window("main") { … }` (après `set_content_protected`) :

```rust
                // Lancement manuel → afficher la fenêtre. Lancement automatique
                // (argument `--autostart` posé par Windows) → rester caché dans
                // la zone de notification, sans flash visuel.
                if !crate::autostart::launched_at_startup() {
                    window.show()?;
                    window.set_focus()?;
                }
```

- [ ] **Step 3 : Vérifier la compilation**

```powershell
cargo check --manifest-path src-tauri/Cargo.toml
```
Attendu : compilation **sans erreur** ni avertissement `dead_code`.

- [ ] **Step 4 : Smoke-test manuel rapide (lancement manuel)**

```powershell
npm run tauri dev
```
Attendu : la fenêtre principale **s'apparaît normalement** (comportement inchangé au lancement manuel). Fermer la fenêtre → l'app reste dans le tray.

- [ ] **Step 5 : Commit**

```bash
git add src-tauri/tauri.conf.json src-tauri/src/lib.rs
git commit -m "feat(autostart): démarrer caché dans le tray en lancement automatique"
```

---

## Task 6 : Front — type + case à cocher

**Files:**
- Modify: `src/lib/tauri.ts` (interface `Settings` ~l.89-93)
- Modify: `src/views/PreferencesView.tsx` (carte de réglages ~l.71-145)

- [ ] **Step 1 : Miroir TypeScript**

Dans `src/lib/tauri.ts`, interface `Settings` :

```ts
/** Réglages persistés de l'application. */
export interface Settings {
  save_dir: string;
  format: ExportFormat;
  hotkeys: Hotkeys;
  /** Inscrit l'application au démarrage de Windows. */
  autostart: boolean;
}
```

- [ ] **Step 2 : Ajouter la case à cocher**

Dans `src/views/PreferencesView.tsx`, dans la carte `<div className="mt-5 space-y-4 …">`, **en premier** (avant le `Field` « Dossier d'enregistrement ») :

```tsx
        <label className="flex cursor-pointer items-start gap-2.5">
          <input
            type="checkbox"
            className="mt-0.5 size-4 accent-accent"
            checked={draft.autostart}
            onChange={(e) => patch({ autostart: e.target.checked })}
          />
          <span className="text-[12px] font-semibold">
            Lancer ScreenCapt au démarrage de Windows
            <span className="ml-2 text-[11px] font-normal text-muted">
              démarre dans la zone de notification
            </span>
          </span>
        </label>
```

> Si l'utilitaire `accent-accent` n'existe pas dans cette version de Tailwind, remplacer par `accent-[var(--color-accent)]`.

- [ ] **Step 3 : Vérifier les types**

Sous WSL :
```bash
npx tsc --noEmit
```
Attendu : **0 erreur**.

- [ ] **Step 4 : Commit**

```bash
git add src/lib/tauri.ts src/views/PreferencesView.tsx
git commit -m "feat(preferences): case « Lancer au démarrage de Windows »"
```

---

## Task 7 : Vérification finale (Windows) + documentation

**Files:**
- Modify: `AGENTS.md` (mention « démarrage auto » déjà présente → vérifier qu'elle est exacte)

- [ ] **Step 1 : Tests Rust complets**

Sous Windows :
```powershell
cargo test --manifest-path src-tauri/Cargo.toml
```
Attendu : **tous les tests passent** (aucune régression ; nouveaux tests `settings` + `autostart` inclus).

- [ ] **Step 2 : Build complet**

```powershell
npm run build
```
Attendu : `tsc` + `vite build` + `tauri build` réussissent ; `.exe` et `.msi` produits dans `src-tauri/target/release/bundle/`.

- [ ] **Step 3 : Tests manuels du comportement**

Depuis l'app (`npm run tauri dev`) :

1. **Activer** : Préférences → cocher « Lancer ScreenCapt au démarrage de Windows » → **Enregistrer**.
   Vérifier l'entrée de registre :
   ```powershell
   reg query "HKCU\Software\Microsoft\Windows\CurrentVersion\Run"
   ```
   Attendu : une valeur (≈ `ScreenCapt`) pointant vers l'exécutable, suivie de `--autostart`.

2. **Relogin** (fermer/rouvrir la session Windows, ou tester l'exe inscrit) :
   Attendu : l'app est dans la **zone de notification**, **aucune** fenêtre principale.

3. **Désactiver** : décocher → Enregistrer.
   ```powershell
   reg query "HKCU\Software\Microsoft\Windows\CurrentVersion\Run"
   ```
   Attendu : l'entrée `ScreenCapt` a **disparu**.

4. **Lancement manuel** : exe sans argument → fenêtre principale **affichée** normalement.

- [ ] **Step 4 : Commit (si `AGENTS.md` modifié)**

```bash
git add AGENTS.md
git commit -m "docs: confirmer le démarrage automatique dans AGENTS.md"
```

---

## Auto-relecture du plan

- **Couverture spec** : §3 modèle → Task 1 ; §4.1 dépendance → Task 2 Step 1 ; §4.3 module → Task 2 ; §4.2 enregistrement plugin → Task 3 ; §4.4 application + auto-réparation → Task 4 ; §5 démarrage caché → Task 5 ; §6 front → Task 6 ; §7 erreurs/tests → Tasks 1/2/7. **Tout est couvert.**
- **Placeholders** : aucun `TBD`/`TODO` ; chaque étape de code contient le code réel.
- **Cohérence des types** : `Settings.autostart: bool` (Rust) ↔ `Settings.autostart: boolean` (TS) ; `ARG`/`parse_arg`/`launched_at_startup`/`apply` nommés de façon identique dans les Tasks 2-5 ; `tauri_plugin_autostart::Builder::new().arg(...).build()` identique en Task 3.
