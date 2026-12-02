# Release GitHub v0.1.0 de ScreenCapt — Plan d'implémentation

> 📌 **Note historique (2026-12-02).** Ce plan a été rédigé pour une première
> release `v0.1.0`. La **publication réelle** a eu lieu en **`v0.2.0`**
> (la version de `package.json`/`Cargo.toml` ayant été portée à `0.2.0` en
> raison des correctifs déjà mergés dans `main`). Le déroulé ci-dessous reste
> exact ; seuls les numéros de version diffèrent.

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Publier la première release GitHub `v0.1.0` de ScreenCapt avec un texte de présentation, le portable `.exe`, le `.msi` et les archives sources automatiques.

**Architecture:** Aucune modification du code applicatif. Les documents (spec + plan) sont mergés dans `main` via une PR dédiée, un tag annoté `v0.1.0` est posé sur `main`, puis une release est créée avec `gh` et les binaires produits localement sous Windows.

**Tech Stack:** Git, GitHub CLI (`gh`), Tauri 2 (build local Windows), WSL Ubuntu pour le pilotage.

**Rappel environnement :** le build ne se lance **jamais** depuis WSL. Les artefacts existent déjà (build local fait par l'utilisateur).

---

## Fichiers concernés

| Chemin | Rôle |
|---|---|
| `docs/superpowers/specs/2026-12-01-screencapt-release-v0.1.0-design.md` | Spec (déjà écrite, commit `88d7115`) |
| `docs/superpowers/plans/2026-12-01-screencapt-release-v0.1.0.md` | Ce plan |
| `/tmp/opencode/release-notes-v0.1.0.md` | Texte des notes de release (fichier temporaire, non versionné) |
| `/tmp/opencode/ScreenCapt_0.1.0_x64_portable.exe` | Copie renommée du portable (fichier temporaire) |

**Aucun fichier de code n'est modifié.**

---

## Task 1 — Fusionner les documents dans `main`

**Files:**
- Modify: rien (opérations Git)

- [ ] **Step 1 : Committer le plan sur la branche des documents**

Run:
```bash
cd /mnt/c/dev/10_ScreenCapt/SceenCapt_app
git checkout docs/release-v0.1.0
git add docs/superpowers/plans/2026-12-01-screencapt-release-v0.1.0.md
git -c user.name="DjoAHP" -c user.email="djo@local" commit -m "docs(release): plan d'implémentation de la release v0.1.0"
git status --short
```
Expected : arbre **propre** ; branche `docs/release-v0.1.0` avec 2 commits (spec `88d7115` + plan).

- [ ] **Step 2 : Pousser la branche**

Run:
```bash
git push -u origin docs/release-v0.1.0
```
Expected : `* [new branch] docs/release-v0.1.0 -> docs/release-v0.1.0`.

- [ ] **Step 3 : Ouvrir la PR**

Run:
```bash
gh pr create --base main --head docs/release-v0.1.0 \
  --title "docs(release): spécification et plan de la release v0.1.0" \
  --body "Documents de préparation de la release v0.1.0. Aucun changement de code."
```
Expected : URL `https://github.com/DjoAHP/ScreenCapt/pull/N`.

- [ ] **Step 4 : Fusionner et nettoyer**

Run:
```bash
gh pr merge --merge --delete-branch
git checkout main && git fetch --prune origin && git merge --ff-only origin/main
git log --oneline -2
```
Expected : `main` contient le merge de la PR docs ; branche locale `docs/release-v0.1.0` supprimée.

---

## Task 2 — Vérification des artefacts (utilisateur, Windows)

**Files:** aucun.

- [ ] **Step 1 : Confirmer l'existence et la taille des fichiers**

Run (PowerShell) :
```powershell
cd C:\dev\10_ScreenCapt\SceenCapt_app
Get-Item src-tauri\target\release\screencapt.exe
Get-Item src-tauri\target\release\bundle\msi\ScreenCapt_0.1.0_x64_en-US.msi
```
Expected : `screencapt.exe` ≈ 7,97 Mo ; `ScreenCapt_0.1.0_x64_en-US.msi` ≈ 3,73 Mo.

- [ ] **Step 2 : Tester le portable**

Double-cliquer `src-tauri\target\release\screencapt.exe`.
Expected : l'application démarre (icône dans la zone de notification), capture fonctionnelle. Aucun avertissement SmartScreen ne doit s'afficher pour un exécutable **local** (il apparaît surtout pour un fichier téléchargé).

- [ ] **Step 3 : Tester l'installation du MSI**

Double-cliquer `ScreenCapt_0.1.0_x64_en-US.msi`, installer, lancer depuis le menu Démarrer, puis **désinstaller** (Paramètres → Applications).
Expected : installation, lancement, puis désinstallation propres.

- [ ] **Step 4 : Rapporter les résultats**

Confirmer les 3 points à l'agent. En cas d'échec → traiter via `systematic-debugging` **avant** de continuer.

---

## Task 3 — Poser le tag `v0.1.0`

**Files:** aucun.

- [ ] **Step 1 : Vérifier qu'on est sur `main` à jour**

Run:
```bash
cd /mnt/c/dev/10_ScreenCapt/SceenCapt_app
git checkout main
git status --short
git log --oneline -1
git tag -l
```
Expected : arbre propre, HEAD = dernier merge de `main`, **aucun tag** listé.

- [ ] **Step 2 : Créer le tag annoté**

Run:
```bash
git tag -a v0.1.0 -m "ScreenCapt v0.1.0 — première version"
```
Expected : aucune sortie (succès silencieux).

- [ ] **Step 3 : Vérifier le tag local**

Run:
```bash
git show --no-patch --format="%H %(describe:tags)" v0.1.0
```
Expected : affiche le hash de `main` (`ca84148…` ou le merge docs) et `v0.1.0`.

- [ ] **Step 4 : Pousser le tag**

Run:
```bash
git push origin v0.1.0
```
Expected : `* [new tag] v0.1.0 -> v0.1.0`.

- [ ] **Step 5 : Commit**

Aucun commit : un tag n'est pas un commit.

---

## Task 4 — Créer la release GitHub

**Files:**
- Create: `/tmp/opencode/release-notes-v0.1.0.md`
- Create: `/tmp/opencode/ScreenCapt_0.1.0_x64_portable.exe` (copie)

- [ ] **Step 1 : Écrire le texte des notes**

Run:
```bash
cat > /tmp/opencode/release-notes-v0.1.0.md <<'EOF'
**ScreenCapt** est un outil de capture d'écran pour **Windows**, pensé comme un
juste milieu entre la simplicité de l'outil natif de Windows et la puissance de
ShareX, avec une interface sombre inspirée du *glassmorphism*.

Cette première version couvre le socle : capture **plein écran / zone /
fenêtre**, **raccourcis globaux configurables**, **barre flottante** des modes,
**aperçu** avec copie ou enregistrement, icône dans la zone de notification,
démarrage automatique et préférences.

**Installation** : soit le `.exe` **portable** (aucune installation), soit le
`.msi`. Windows 10/11 64 bits. L'application n'étant **pas signée**, Windows
affichera un avertissement SmartScreen au premier lancement (*Informations
complémentaires → Exécuter quand même*). L'éditeur et la bibliothèque
arriveront dans des versions ultérieures.
EOF
```
Expected : fichier créé (vérifier avec `wc -l /tmp/opencode/release-notes-v0.1.0.md` → ≈ 12 lignes).

- [ ] **Step 2 : Copier le portable sous son nom final**

Run:
```bash
cp /mnt/c/dev/10_ScreenCapt/SceenCapt_app/src-tauri/target/release/screencapt.exe \
   /tmp/opencode/ScreenCapt_0.1.0_x64_portable.exe
ls -la /tmp/opencode/ScreenCapt_0.1.0_x64_portable.exe
```
Expected : fichier de ≈ 7,97 Mo.

> **Note :** `gh` nomme l'asset d'après le **nom du fichier local**. D'où la copie renommée.

- [ ] **Step 3 : Créer la release avec les deux artefacts**

Run:
```bash
gh release create v0.1.0 \
  --title "ScreenCapt v0.1.0 — première version" \
  --notes-file /tmp/opencode/release-notes-v0.1.0.md \
  --attach /tmp/opencode/ScreenCapt_0.1.0_x64_portable.exe \
  --attach "/mnt/c/dev/10_ScreenCapt/SceenCapt_app/src-tauri/target/release/bundle/msi/ScreenCapt_0.1.0_x64_en-US.msi"
```
Expected : affiche l'URL `https://github.com/DjoAHP/ScreenCapt/releases/tag/v0.1.0`.

- [ ] **Step 4 : Commit**

Aucun commit (la release n'est pas du code).

---

## Task 5 — Vérifier la release

**Files:** aucun.

- [ ] **Step 1 : Lister les assets**

Run:
```bash
gh release view v0.1.0
```
Expected : titre correct, **2 assets** — `ScreenCapt_0.1.0_x64_portable.exe` et `ScreenCapt_0.1.0_x64_en-US.msi`.

- [ ] **Step 2 : Confirmer les archives sources**

Ouvrir `https://github.com/DjoAHP/ScreenCapt/releases/tag/v0.1.0`.
Expected : sous les assets, les liens **Source code (zip)** et **Source code (tar.gz)** sont présents (générés automatiquement par GitHub).

- [ ] **Step 3 : Consigner le résultat**

Rapporter l'URL et la liste des assets à l'utilisateur. Si un asset manque → vérifier le nom du fichier local utilisé pour `--attach` (le nom final de l'asset en dépend) puis corriger via `gh release upload v0.1.0 <fichier> --clobber`.

---

## Procédure d'annulation (en cas d'erreur)

```bash
# Supprimer la release (garde le tag)
gh release delete v0.1.0 --yes

# Supprimer le tag, local puis distant
git tag -d v0.1.0
git push origin :refs/tags/v0.1.0
```

---

## Auto-revue du plan

**Couverture de la spec :**
- §1 objectif → Tasks 3-5.
- §3 décisions (v0.1.0, build local, artefacts, nommage, tag) → Tasks 3-4 (nommage à Step 2).
- §4 constats (versions cohérentes, pas de modif) → aucune tâche de code : voulu.
- §5 artefacts → Task 2 (vérif) + Task 4 (copie/attach).
- §6 répartition → Task 2 (utilisateur) vs Tasks 1/3/4/5 (agent).
- §7 notes de release → Task 4 Step 1 (texte identique à la spec).
- §8 risques → annulation, note `gh` nom d'asset, rappel build Windows.
- §9 critères de succès → Task 2 (tests) + Task 5 (assets + sources).

**Placeholders :** aucun (`TBD`/`TODO` absents).

**Cohérence :** nom de fichier `ScreenCapt_0.1.0_x64_portable.exe` identique en spec §3/§5, Task 2 implicite et Task 4 Step 2. Titre de release identique en spec §7 et Task 4 Step 3.
