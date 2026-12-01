# Spec — Release GitHub v0.1.0 de ScreenCapt

**Date :** 2026-12-01
**Branche :** `docs/release-v0.1.0`

---

## 1. Objectif

Publier la **première release GitHub** de ScreenCapt (`DjoAHP/ScreenCapt`) sous
l'étiquette **`v0.1.0`** : une page de release avec un titre, un texte de
présentation, les binaires Windows et les archives de sources.

Cette release sert à **valider** que la chaîne build → publication fonctionne de
bout en bout et à produire un premier livrable installable.

## 2. Hors périmètre

- **Signature de code** (certificat payant) → avertissement SmartScreen assumé.
- **Intégration continue / `tauri-action`** → sujet séparé, pour les prochaines
  versions.
- **Publications store** (Microsoft Store, winget) → non prévu.
- **Notes de version auto-générées** par GitHub → texte rédigé à la main.

## 3. Décisions

| Décision | Valeur | Justification |
|---|---|---|
| Numéro de version | `v0.1.0` | SemVer : `0.x` = pré-développement, API mouvante ; éditeur et bibliothèque pas encore là |
| Méthode de build | **Locale, sous Windows** | Rapide, reproductible sur la machine de dev, pas de YAML à écrire |
| Artefacts joints | **portable `.exe` + `.msi`** | Un exécutable sans installation + un vrai installateur |
| Nom du portable | `ScreenCapt_0.1.0_x64_portable.exe` | Cohérent avec les installeurs (`ScreenCapt_0.1.0_x64_*`) |
| Tag | `v0.1.0` sur `main` | Aucune modification de code n'est nécessaire |

## 4. Constats sur le dépôt (état au moment de la rédaction)

- `package.json` = `0.1.0`, `src-tauri/Cargo.toml` = `0.1.0` → **cohérents**.
- `src-tauri/tauri.conf.json` tire sa version de `../package.json` (pas de
  duplication).
- Icônes présentes, dont `icons/icon.ico` (requis Windows).
- `bundle.targets` = `"all"` → le build produit MSI **et** NSIS ; on ne joint
  que le MSI (le NSIS reste dans `target/`, ignoré par Git).
- Aucun tag existant ; aucun `.github/workflows`.
- `src-tauri/target/` est **ignoré par Git** (à confirmer au moment du build).

## 5. Artefacts produits (déjà générés par le build local)

| Fichier | Chemin | Taille constatée |
|---|---|---|
| Portable | `src-tauri/target/release/screencapt.exe` | 7,97 Mo |
| MSI | `src-tauri/target/release/bundle/msi/ScreenCapt_0.1.0_x64_en-US.msi` | 3,73 Mo |

Le portable est **renommé** en `ScreenCapt_0.1.0_x64_portable.exe` au moment de
l'upload (copie, pas de modification du binaire).

## 6. Répartition manuel / automatisé

| Qui | Étape |
|---|---|
| **Utilisateur (Windows)** | Lancer `npm run tauri build` ; tester le portable et le MSI |
| **Agent (WSL)** | Tag `v0.1.0`, création de la release `gh`, attachement des fichiers, vérification |

## 7. Notes de release (texte final)

**Titre :** `ScreenCapt v0.1.0 — première version`

> **ScreenCapt** est un outil de capture d'écran pour **Windows**, pensé comme
> un juste milieu entre la simplicité de l'outil natif de Windows et la
> puissance de ShareX, avec une interface sombre inspirée du *glassmorphism*.
>
> Cette première version couvre le socle : capture **plein écran / zone /
> fenêtre**, **raccourcis globaux configurables**, **barre flottante** des
> modes, **aperçu** avec copie ou enregistrement, icône dans la zone de
> notification, démarrage automatique et préférences.
>
> **Installation** : soit le `.exe` **portable** (aucune installation), soit le
> `.msi`. Windows 10/11 64 bits. L'application n'étant **pas signée**, Windows
> affichera un avertissement SmartScreen au premier lancement (*Informations
> complémentaires → Exécuter quand même*). L'éditeur et la bibliothèque
> arriveront dans des versions ultérieures.

## 8. Risques et pièges

| Risque | Mitigation |
|---|---|
| Build lancé depuis WSL → binaires Linux, outil cassé sous Windows | Ne builder que sous **PowerShell** |
| Binaires committés par erreur | `target/` ignoré ; on attache via `gh`, jamais via Git |
| Warnings SmartScreen interprétés comme un bug | Documenté dans les notes |
| Dépôt **privé** → release non publique | Connu et accepté pour cette phase |
| Tag posé sur un commit non voulu | Tag explicite sur `main` après fusion de la PR docs |
| `Cargo.toml` et `package.json` désynchronisés | Vérifiés à l'étape 1 du plan |

## 9. Critères de succès

1. La page de release `v0.1.0` existe, avec le titre et les 3 paragraphes.
2. Deux fichiers joints téléchargeables : `ScreenCapt_0.1.0_x64_portable.exe`
   et `ScreenCapt_0.1.0_x64_en-US.msi`.
3. Les liens **Source code (zip)** et **(tar.gz)** sont présents (générés par
   GitHub).
4. Le portable se lance sans installation ; le MSI s'installe puis se
   désinstalle proprement.
5. Aucune modification du code applicatif pour cette release.
