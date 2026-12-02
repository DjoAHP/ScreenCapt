# ScreenCapt — Instructions du projet

## Vision du produit

Logiciel **personnel** de capture d'écran pour **Windows**, inspiré de l'outil
Capture d'écran intégré à Windows et des possibilités de **ShareX**, mais avec
une expérience utilisateur plus moderne, fluide et agréable.

- Positionnement visé : équilibre entre **simplicité** (Snipping Tool) et
  **puissance** (ShareX).
- Design : approche **sombre**, contemporaine, inspirée du **Glassmorphism**,
  sans sacrifier lisibilité et ergonomie.
- Objectif : application **évolutive**, que l'on enrichit progressivement
  **sans la transformer en usine à gaz**.

### Trois espaces d'interface envisagés
1. **Fenêtre principale** — accès aux fonctionnalités et aux paramètres
   (Accueil, Préférences).
2. **Interface flottante** — accès rapide aux modes de capture (déclenchable par
   raccourci clavier global).
3. **Éditeur intégré** — annotation/modification immédiate après capture.

## Stack technique

| Couche | Technologie |
|--------|-------------|
| Frontend | React + TypeScript + Tailwind CSS + Vite |
| Desktop | Tauri 2 |
| Backend système | Rust (API natives Windows) |
| Cible | **Windows uniquement** (v1) |

Côté Rust, on s'appuiera sur les API Windows natives via le crate officiel
`windows` (Win32 / WinRT) : DXGI Desktop Duplication, Windows.Graphics.Capture,
Windows OCR, `RegisterHotKey`, presse-papier, tray, etc.

## Environnement de développement (règle critique)

Comme tout projet **Tauri + Windows** :

| Action | Environnement |
|--------|---------------|
| Éditer le code, git, OpenCode, `npm install` (devDependencies pures) | **WSL Ubuntu** |
| `npm install` (binaires natifs), `tauri dev`, `tauri build`, `npm run preview` | **Windows (PowerShell)** |

- **Ne jamais** lancer un build/`tauri` critique depuis WSL si on build côté
  Windows (binaires natifs différents → casse le toolchain).
- Chemins partagés : `/mnt/c/dev/10_ScreenCapt/SceenCapt_app` (WSL)
  = `C:\dev\10_ScreenCapt\SceenCapt_app` (Windows) → même dossier physique.

## Méthode de travail — 5 phases

1. **Brainstorming** — explorer concept, fonctionnalités, interactions.
2. **Analyse technique** — API Windows, crates Rust, Tauri, approches.
3. **Conception** — organisation, interfaces, responsabilités front/back.
4. **Roadmap** — étapes petites, indépendantes, testables.
5. **Développement** — uniquement après accord explicite.

> ⚠️ **Ne jamais commencer l'implémentation sans accord explicite de l'utilisateur.**
> Avancer **étape par étape** et attendre les retours.

## Règles d'or

- **Simplicité et maintenabilité** avant l'exhaustivité des fonctionnalités.
- **Pas de dépendance inutile** — chaque crate/package doit se justifier.
- **Pas de fonctionnalité complexe** sans valeur réelle (YAGNI).
- **Expliquer les concepts Rust** au fur et à mesure (l'utilisateur débute en
  Rust mais maîtrise React/TS/Vite/Tailwind).
- Toute réponse d'assistance : **en français**.

## Gestion de version / GitHub

- Dépôt GitHub **privé**, sur le compte **DjoAHP**, à créer **après la première
  implémentation** fonctionnelle.
- Stratégie de branches : **une branche (distante) dédiée par modification
  future** → intégration via Pull Request dans `main`.
- Branche principale : `main`.

## Structure du dépôt (à affiner lors de la conception)

```
SceenCapt_app/
├── src/                    # Frontend React
├── src-tauri/              # Backend Rust (Tauri 2)
│   ├── src/
│   └── Cargo.toml
├── docs/
│   └── superpowers/        # Documents de conception (specs) et plans
│       ├── specs/
│       └── plans/
├── AGENTS.md
└── package.json
```

## Notes

- `.superpowers/` contient les mockups du brainstorming → à ajouter au
  `.gitignore` (non versionné).
- Sous-projets et **état** (chacun a son propre cycle spec → plan → code) :
  1. **SP1 — Socle** : capture (écran / zone / fenêtre), raccourcis globaux,
     tray, copier/enregistrer, démarrage auto. — ✅ **livré**.
  2. **SP2 — Éditeur** : annotation complète (SP2a), puis **SP2b** — stylo libre,
     recadrage, zoom/déplacement. — ✅ **livré** (SP2b fusionné le 2026-12-02,
     PR #24).
  3. **SP1.5 — Capture différée** : à faire (seule fonctionnalité restante).

> La **bibliothèque** (historique indexé en SQLite) a été **retirée** le
> 2026-12-02 : les « captures récentes » de l'Accueil (lecture directe du
> dossier d'enregistrement) suffisent.
>
> Les sous-projets **SP2.5 — Flou / pixellisation** et **SP3 — Avancé**
> (capture défilante, OCR, épinglage, pipette, vidéo) ont également été
> **retirés** le 2026-12-02 : sans valeur réelle pour un usage personnel
> (YAGNI). La roadmap restante se limite donc à **SP1.5 — Capture différée**.
>
> **Différés volontaires** (facultatifs, non planifiés) dans l'éditeur :
> zoom/pan au bouton du milieu, recalcul « Ajuster » au redimensionnement
> (`ResizeObserver`), correction du léger décalage (~1 px) lié à la bordure du
> canvas (préexistant SP2a).
