# ScreenCapt — Phase 3.3 : Maquettes & interfaces

- **Date** : 2026-11-30
- **Statut** : Validé (Phase 3.3)
- **Objet** : description des écrans et des interactions, alignée sur le Design
  system (Phase 3.2).
- **Maquettes** : fichiers HTML dans `docs/superpowers/mockups/`.

---

## Fichiers de maquettes

| Fichier | Contenu |
|---|---|
| `mockups/architecture.html` | Schéma d'architecture (4 couches) |
| `mockups/design-system.html` | Palette, accent, verre, typo, composants |
| `mockups/floating-bar.html` | 3 dispositions de barre flottante (A retenue) |
| `mockups/main-window.html` | Fenêtre principale (Accueil) |
| `mockups/capture-flow.html` | Overlay de sélection + aperçu flottant |
| `mockups/editor.html` | Éditeur d'annotation |

> Pour les visualiser : les ouvrir dans un navigateur (le serveur de brainstorming
> les a servis). Ce sont des **maquettes statiques** (HTML/CSS), pas du code de
> production.

---

## 1. Barre flottante (menu des modes)

**Disposition A** — pill **horizontale, haut-centrée**, discrète, position
constante. Contenu : Écran · Fenêtre · Zone · Différé (à terme) + Fermer.
Style : verre sombre, élément actif surligné à l'accent cyan.

## 2. Fenêtre principale

Navigation **latérale** + contenu :

- **Accueil** : capture rapide (cartes Zone / Fenêtre / Écran + raccourcis) et
  **captures récentes** (vignettes + dimensions/format).
- **~~Bibliothèque~~** : historique visuel, recherche, réédition — *retirée le
  2026-12-02*.
- **Préférences** : dossier de sauvegarde, format par défaut, raccourcis (SP1).

## 3. Overlay de sélection (écran **gelé**)

- L'écran est **figé** dès le déclenchement (image stable).
- Fond **atténué** hors sélection ; rectangle au **contour accent**.
- **Poignées** aux angles + triangle de redimensionnement.
- **Étiquette de dimensions** (ex. `640 × 480`).
- **Loupe** (zoom sur l'image gelée).
- Indication : *« Cliquez-glissez pour sélectionner · Échap pour annuler »*.

## 4. Aperçu flottant (post-capture)

- Carte en **verre** avec **badge « Copié ✓ »** (copie automatique déjà faite).
- Aperçu de l'image.
- **4 actions** : **Enregistrer** (primaire) · Annoter · Épingler · Fermer.
- **Placement** : juste **en dessous de la zone capturée**, avec
  **repositionnement automatique** s'il sort de l'écran.
- Disparition automatique après un délai, ou sur `Échap` / `Fermer`.

## 5. Éditeur d'annotation

- **Barre de titre** : nom du fichier.
- **Barre d'outils** : Flèche · Rectangle · Ellipse · Texte · Stylo · Recadrer —
  puis **couleurs**, **épaisseur/taille**, **annuler / rétablir**.
- **Canevas** : la capture, sur fond damier.
- **Pied de page** : **zoom** + dimensions, et actions **Annuler · Copier ·
  Enregistrer**.

---

## 6. Décisions d'interaction

| Point | Décision |
|---|---|
| Placement de l'aperçu | Juste sous la zone capturée, repositionné si nécessaire |
| Action principale de l'éditeur | **Enregistrer** (et **Copier** en alternative) |
| Copie automatique | Dès la capture (badge de confirmation) |
| Annulation | `Échap` à toutes les étapes (sélection, aperçu, éditeur) |
| Accent visuel | Cyan `#22C3E6` (sélection, focus, poignées, actifs) |

---

## 7. Reste à concevoir (SP2+ / détails)

- Écran **Préférences** détaillé (formulaire) — SP1/SP2.
- Détails de l'éditeur : recadrage, curseur/sélection d'annotations.
- Écran **Bibliothèque** (SP3), **flou/pixellisation** (SP2.5), aperçu du
  **pin/épinglage** (SP4) → **retirés le 2026-12-02**.
