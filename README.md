<p align="center">
  <img src="assets/banner.webp" alt="ScreenCapt-banner"/>
</p>

<p align="center">
  <img src="https://img.shields.io/github/package-json/v/DjoAHP/ScreenCapt?label=version&color=53B7AB" alt="Version" />
</p>

# ScreenCapt

Logiciel personnel de capture d'écran pour **Windows**, moderne et fluide :
équilibre entre la simplicité de l'outil Windows intégré et la puissance de
ShareX. Thème sombre / glassmorphism.

## Stack

| Couche | Technologie |
|--------|-------------|
| Frontend | React + TypeScript + Tailwind CSS + Vite |
| Desktop | Tauri 2 |
| Backend système | Rust (API natives Windows) |
| Cible | Windows uniquement (v1) |

## Environnement de développement (règle critique)

| Action | Environnement |
|--------|---------------|
| Éditer le code, git, OpenCode | **WSL Ubuntu** |
| `npm install`, `npm run tauri dev`, `npm run build` | **Windows (PowerShell)** |

⚠️ Ne **jamais** lancer `npm install` ni un build Tauri depuis WSL : cela
installerait des binaires natifs Linux et casserait le toolchain Windows.

Chemin partagé : `/mnt/c/dev/10_ScreenCapt/SceenCapt_app` (WSL)
= `C:\dev\10_ScreenCapt\SceenCapt_app` (Windows).

## Commandes (depuis PowerShell)

```powershell
cd C:\dev\10_ScreenCapt\SceenCapt_app
npm install          # première fois / après modif des dépendances
npm run tauri dev    # dev : Rust + Vite + fenêtre Tauri
npm run build        # prod : tsc + vite build + tauri build
npm run dev          # Vite seul (http://localhost:1420) — debug UI sans Rust
```

## Documentation

La conception (5 phases) est dans `docs/superpowers/` :

- `specs/` — brainstorming produit, analyse technique, architecture, design system, maquettes.
- `plans/` — roadmap d'implémentation (SP1 — Socle).
- `mockups/` — maquettes HTML versionnées.
