# ScreenCapt — Barre flottante des modes — Spécification

- **Date** : 2026-12-01
- **Statut** : Validé (brainstorming)
- **Objet** : concevoir la **barre flottante des modes** — le deuxième espace
  d'interface du design (« interface flottante »), qui donne accès aux modes de
  capture par un raccourci global.
- **Dépend de** : SP1 (jalons A→H) fusionné. Aucun prérequis non implémenté.
- **Maquette de référence** : `docs/superpowers/mockups/floating-bar.html`
  (disposition **A** retenue).

---

## 1. Objectif

Offrir un **accès rapide et discret aux modes de capture** (écran / fenêtre /
zone) sans passer par la fenêtre principale ni le tray. La barre forme, avec les
raccourcis globaux déjà livrés, le **déclenchement « hybride »** arrêté dans le
design initial (`design.md` §2) : un raccourci par mode **+** cette barre.

La barre est le **troisième espace d'interface** du produit (après la fenêtre
principale et l'aperçu) ; l'éditeur suivra en SP2.

---

## 2. Décisions arrêtées (brainstorming)

| Sujet | Décision |
|---|---|
| **Forme** | Disposition **A** : pill **horizontale, haut-centrée**, discrète, position constante (déjà validée en Phase 3.3). |
| **Apparition** | **Cachée au démarrage**. Un **raccourci global** l'affiche / la masque (bascule). |
| **Disparition** | Se masque **dès qu'un mode est choisi**, sur **`Échap`** et sur **Fermer**. Pas de minuterie de disparition automatique. |
| **Position** | **Haut-centrée sur le moniteur du curseur** (« là où l'utilisateur travaille »). **Non déplaçable** (position constante). |
| **Contenu v1** | **Écran · Fenêtre · Zone** + **Fermer**. Le bouton **« Différé »** est **hors périmètre** (relève de SP1.5). |
| **Style** | Verre sombre (glassmorphism), élément **actif surligné à l'accent cyan** — aligné sur le design system existant. |
| **Fenêtre** | Options **identiques à `preview`** (transparente, sans décorations, `alwaysOnTop`, `skipTaskbar`…) **+** protection capture. |
| **Logique de capture** | **Réutilisée**, jamais dupliquée : les boutons déclenchent les mêmes flux que les raccourcis et le tray. |

---

## 3. Architecture

### 3.1 Nouvelle fenêtre `floating-bar`

Déclarée dans `src-tauri/tauri.conf.json`, à côté de `preview`/`overlay` (donc
**créée cachée au démarrage**, comme elles — son front est prêt avant le premier
affichage).

```json
{
  "label": "floating-bar",
  "title": "Barre flottante",
  "width": 260,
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

- La **taille déclarée est logique** ; la position est calculée en **physique**
  (comme `preview.rs`), pour rester juste en DPI mixte.
- `focus:false` au démarrage : le focus est demandé **explicitement** au moment
  de l'affichage (`set_focus`), exactement comme l'aperçu.

### 3.2 Module Rust `floating.rs`

Responsabilités **séparées** (géométrie pure d'un côté, effets système de
l'autre), sur le modèle de `preview.rs` :

- `placement(monitor: Rect, width: i32, height: i32) -> (i32, i32)` —
  **fonction pure, testable** : coin haut-gauche de la barre pour un moniteur
  donné (centrage horizontal + marge supérieure).
- `show(app: &AppHandle) -> AppResult<()>` — récupère la fenêtre, calcule la
  position (moniteur du curseur), active la protection capture, affiche + focus.
- `hide(app: &AppHandle) -> AppResult<()>` — masque la fenêtre.
- `toggle(app: &AppHandle) -> AppResult<()>` — masque si visible, affiche sinon.

### 3.3 Déclenchement de mode **mutualisé**

Aujourd'hui, `hotkeys.rs` et `tray.rs` dupliquent chacun un `match` sur les
modes, et les constantes de mode (`MODE_SCREEN`…) vivent dans `hotkeys.rs`. On
regroupe la **source unique** dans un module dédié :

```rust
// src-tauri/src/modes.rs
pub const SCREEN: &str = "screen";
pub const WINDOW: &str = "window";
pub const REGION: &str = "region";

/// Déclenche le flux de capture d'un mode donné (écran / fenêtre / zone).
pub fn trigger(app: &AppHandle, mode: &str) -> AppResult<()>;
```

- `hotkeys.rs`, `tray.rs` **et** la barre flottante l'appellent : un seul endroit
  à corriger, et la barre ne réimplémente aucune logique de capture.
- Les constantes de mode **déménagent** dans `modes.rs` (source unique) ;
  `hotkeys.rs` les **réutilise** au lieu de les redéfinir. Le mode « barre
  flottante » n'est **pas** un mode de capture : il est géré à part (bascule).
- *(Refactor ciblé, limité à ce qui sert le jalon — pas de refonte large.)*

### 3.4 Commandes exposées au front

- `hide_floating_bar(app)` — appelée par **Fermer** et **`Échap`**.
- `floating_bar_run(app, mode: String)` — appelée au clic d'un mode :
  **masque d'abord** la barre (pour qu'elle n'obstrue pas l'overlay / n'apparaisse
  pas dans la capture), **puis** appelle `modes::trigger`.

> Masquer **avant** de déclencher est essentiel pour le mode **zone** (l'overlay
> couvre tout l'écran) et pour le mode **écran** (l'image doit être propre).

Enregistrées dans `lib.rs::generate_handler!`.

### 3.5 Raccourci global de bascule

Ajout d'un champ à `Settings.hotkeys` :

```rust
pub struct Hotkeys {
    pub screen: String,
    pub window: String,
    pub region: String,
    #[serde(default = "default_floating_bar_hotkey")]
    pub floating_bar: String, // ex. « Ctrl+Shift+B »
}
```

- **Valeur par défaut** : `Ctrl+Shift+B` (configurable dans les Préférences).
- `#[serde(default = …)]` : un `settings.json` existant (sans ce champ) reste
  **lisible** — la nouvelle clé prend sa valeur par défaut. Aucune migration.
- Enregistrement dans `hotkeys::init` (nouveau mode « floating_bar ») ; le
  gestionnaire bascule la barre via `floating::toggle`. Un raccourci déjà pris
  par une autre application est **journalisé sans bloquer**, comme les autres.

### 3.6 Frontend

- `src/main.tsx` : brancher le **label** `floating-bar` sur un nouveau composant
  (comme `preview`/`overlay`).
- `src/windows/FloatingBarWindow.tsx` : la pill (Écran · Fenêtre · Zone ·
  Fermer), style verre sombre, actif cyan. Clic = `floatingBarRun(mode)` ;
  **`Échap`** et **Fermer** = `hideFloatingBar()`.
- `src/index.css` : classe `.window-floating-bar` (fond **transparent**, comme
  `window-preview`).
- `src/lib/tauri.ts` : `hideFloatingBar()` et `floatingBarRun(mode)` (conventions
  `snake_case` + wrappers camelCase, comme le reste du fichier).

### 3.7 Permissions

`src-tauri/capabilities/default.json` : ajouter `"floating-bar"` à la liste
`windows`. Aucune permission supplémentaire (les commandes sont les nôtres).

---

## 4. Flux (interaction de référence)

```
Raccourci « barre flottante » (Ctrl+Shift+B)
        │  (bascule)
        ▼
  Barre visible, haut-centrée sur le moniteur du curseur
        │
        ├── clic « Écran »   → masquer la barre → capture_monitor_and_show
        ├── clic « Fenêtre » → masquer la barre → sélecteur de fenêtre (overlay)
        ├── clic « Zone »    → masquer la barre → sélecteur de zone (overlay)
        ├── Fermer / Échap   → masquer la barre
        └── re-raccourci     → masquer la barre (bascule)
                                   │
                                   ▼
              Aperçu flottant + copie auto (flux SP1 existant, inchangé)
```

---

## 5. Positionnement

Pour le moniteur `M` (pixels physiques) et la taille physique `w × h` de la
barre :

```
x = M.x + (M.width  - w) / 2      // centrage horizontal
y = M.y + TOP_MARGIN              // marge depuis le haut (ex. 24 px)
```

- `TOP_MARGIN` : constante du module (discrète, hors des zones système).
- Le **moniteur du curseur** est obtenu par la même source que les captures
  (`capture::monitor`), afin de rester cohérent en multi-écrans.
- **Bornage** : `x` est contraint à rester **dans** le moniteur (défense en
  profondeur si une barre plus large que l'écran était un jour configurée).

---

## 6. Réglages & Préférences

- `PreferencesView.tsx` : ajouter un champ pour le raccourci **« barre
  flottante »**, à côté des trois raccourcis de mode, avec la même ergonomie
  (saisie du raccourci + enregistrement via `set_settings`).
- `get_settings`/`set_settings` : aucun changement de contrat (le champ voyage
  dans l'objet `Settings` déjà exposé).

---

## 7. Cas limites

| Cas | Comportement attendu |
|---|---|
| Barre déjà visible → raccourci | **Masque** (bascule réelle). |
| Choix d'un mode | Barre **masquée avant** le déclenchement (overlay/capture propres). |
| Raccourci déjà pris par une autre app | **Journalisé**, on continue (le réglage est conservé). |
| Barre visible pendant une capture | **Jamais** capturée (`set_content_protected(true)`). |
| Échec du déclenchement d'un mode | Barre **reste masquée** ; l'erreur est journalisée (pas de blocage). |
| Multi-écrans / DPI mixte | Position calculée en **physique** sur le **moniteur du curseur**. |
| `settings.json` ancien (sans `floating_bar`) | Chargé sans erreur ; valeur par défaut appliquée. |

---

## 8. Tests

**Rust (automatisés, sans Windows)** :
- `floating::placement` : centrage sur un moniteur 1080p ; moniteur secondaire
  **décalé** (offset) ; bornage horizontal.
- `settings` : `Hotkeys::default()` définit un `floating_bar` non vide et
  **distinct** des trois autres ; **roundtrip** JSON avec le champ ; **lecture**
  d'un JSON **sans** le champ → valeur par défaut (couverture `serde(default)`).
- `modes::trigger` : la fonction reste testable par ses **branches pures** si
  possible ; sinon, couverture par les tests existants des flux (la logique de
  capture est déjà testée dans `capture`/`overlay`).

**Manuel (Windows, `npm run tauri dev`)** :
1. `Ctrl+Shift+B` → la barre apparaît haut-centrée sur le moniteur du curseur.
2. Re-`Ctrl+Shift+B` → elle disparaît.
3. Clic « Écran » → la barre disparaît **et** l'aperçu apparaît (image **sans**
   la barre).
4. Clic « Zone » puis « Fenêtre » → même schéma (barre absente de l'overlay).
5. `Échap` et « Fermer » → masquent la barre.
6. Sur un **2ᵉ moniteur** (DPI différent), la barre s'affiche bien centrée.
7. Préférences : modifier le raccourci « barre flottante », rouvrir, vérifier
   qu'il est appliqué après redémarrage.

---

## 9. Hors périmètre

- Bouton **« Différé »** (capture différée — SP1.5).
- **Repositionnement par glisser** (la position est constante, par décision).
- **Animations** d'apparition/disparition élaborées.
- **Position persistée par l'utilisateur**.
- Thème clair (le produit est **sombre uniquement**).

---

## 10. Rappels de conception

- **Isolation** : géométrie pure (`placement`) séparée des effets système
  (`show`/`hide`/`toggle`) → testable sans WebView, sur le modèle de `preview.rs`.
- **Une seule source de vérité** pour déclencher un mode (`modes::trigger`),
  partagée par les raccourcis, le tray et la barre.
- **Aucune dépendance nouvelle** ; aucune nouvelle permission.
- **Réversibilité** : la fenêtre est purement additive ; en cas de souci, la
  désactiver n'affecte ni les raccourcis ni le tray.
