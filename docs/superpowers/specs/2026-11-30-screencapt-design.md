# ScreenCapt — Spécification Phase 1 (Produit & Fonctionnalités)

- **Date** : 2026-11-30
- **Statut** : Validé (Phase 1 — Brainstorming)
- **Portée** : produit, fonctionnalités, interactions, découpage en sous-projets.
  L'architecture technique détaillée fera l'objet de la **Phase 2 — Analyse technique**.

---

## 1. Contexte & vision

**ScreenCapt** est un logiciel **personnel** de capture d'écran pour **Windows**.
Il vise un équilibre entre la **simplicité** de l'outil Capture d'écran intégré à
Windows et la **puissance** de ShareX, avec une expérience utilisateur moderne,
fluide et agréable.

- **Design** : approche **sombre**, contemporaine, inspirée du **Glassmorphism**,
  sans sacrifier la lisibilité ni l'ergonomie.
- **Philosophie** : aucune action obligatoire. L'utilisateur capture, dessine,
  colle — les options avancées restent disponibles mais jamais imposées.
- **Objectif d'évolution** : une application que l'on enrichit progressivement,
  **sans la transformer en usine à gaz** (principe YAGNI appliqué).

### Stack technique

React + TypeScript + Tailwind CSS + Vite · **Tauri 2** · **Rust** (API natives
Windows). Cible **Windows uniquement** pour la v1.

### Environnement de développement

Code éditée sous **WSL Ubuntu** ; builds et `tauri dev/build` sous **Windows**
(binaires natifs). Voir `AGENTS.md`.

---

## 2. Positionnement & décisions arrêtées

| Sujet | Décision |
|---|---|
| **Positionnement produit** | Équilibré (socle solide + UX soignée, différenciant au compte-gouttes) |
| **Déclenchement de capture** | **Hybride** : raccourcis globaux dédiés par mode **+** barre flottante |
| **Forme de la barre flottante** | **A** — barre horizontale, haut-centrée, discrète, position constante |
| **Comportement après capture** | **Aperçu flottant + copie automatique** dans le presse-papier |
| **Modes de capture v1** | Écran complet · Fenêtre spécifique · Zone personnalisée |
| **Outils d'annotation (SP2)** | Flèche · Rectangle/ellipse · Texte · Stylo libre · Recadrage |
| **Bibliothèque (SP3)** | Historique visuel · Recherche · Réédition · Formats d'export |
| **Fonctions avancées (SP4)** | Épinglage à l'écran · Capture défilante · Pipette de couleur |
| **Réglages v1** | Dossier de sauvegarde · Format par défaut · Raccourcis configurables |
| **Thème** | **Sombre uniquement** (glassmorphism) |
| **Multi-écrans** | « Écran complet » capture le **moniteur actif** (celui du curseur) |

---

## 3. Flux principal (interaction de référence)

```
Raccourci global
      │
      ├── Zone    → gel de l'écran → sélection au curseur → relâchement
      ├── Fenêtre → surbrillance au survol → clic
      └── Écran   → capture directe du moniteur actif
                        │
                        ▼
          Aperçu flottant + COPIE AUTO (presse-papier)
                        │
        ┌─────────┬─────┴─────┬─────────┬────────┐
     Enregistrer  Annoter   Épingler   Copier   Fermer
                  (éditeur)
```

Principes du flux :

- **Sélection « gelée »** : à l'appui du raccourci de zone, l'écran est figé
  (l'image ne bouge plus) avant la sélection — plus confortable et plus fiable.
- **Copie automatique** dès la capture : l'utilisateur peut coller immédiatement.
- **Aperçu flottant** à proximité de la capture, avec les actions secondaires.
- L'aperçu **disparaît de lui-même** après un délai raisonnable (ou sur `Échap`),
  sans bloquer le flux de travail.

---

## 4. Fonctionnalités par sous-projet

### SP1 — Socle  *(première implémentation)*

**MUST**
- Capture **écran complet** (moniteur actif uniquement en multi-écrans).
- Capture **fenêtre spécifique** (surbrillance au survol, sélection au clic).
- Capture **zone personnalisée** (sélection gelée, poignées de redimensionnement).
- **Raccourcis clavier globaux**, configurables, un par mode.
- **Icône dans la barre système (tray)**.
- **Aperçu flottant** post-capture + **copie automatique** presse-papier.
- **Enregistrer** dans un fichier (dossier configurable).
- **Fenêtre principale** minimale : capture rapide, état, accès aux préférences.
- **Réglages** : dossier de sauvegarde, format par défaut, raccourcis.

**SHOULD**
- Annulation propre (Échap) à chaque étape (sélection, aperçu).
- Retour visuel discret (confirmation de copie/enregistrement).

**COULD (plus tard)**
- Démarrage automatique avec Windows.
- Modèles de nom de fichier.
- Mode différé (timer).

### SP2 — Éditeur d'annotation

**MUST** : Flèche · Rectangle/ellipse · Texte · Stylo libre · Recadrage.
Couleurs, épaisseurs, annulation/rétablissement, export vers fichier/presse-papier.

**Candidat SP2.5** : Flou / pixellisation (masquer des données sensibles).

### SP3 — Bibliothèque

**MUST** : Historique visuel (vignettes) · Recherche · Réédition depuis l'historique ·
Formats d'export (PNG / JPEG / WebP).

**Plus tard** : Tags / favoris · Nettoyage automatique / rétention.
Note : la recherche par texte d'image est liée à l'OCR (non retenu en SP4) → hors périmètre.

### SP4 — Fonctionnalités avancées

**MUST (objectif)** : Épinglage à l'écran (pin) · Capture défilante · Pipette de couleur.

---

## 5. Interfaces (les trois espaces)

1. **Fenêtre principale** — navigation à trois zones : *Accueil* (capture rapide,
   état de l'app), *Bibliothèque*, *Préférences*.
2. **Barre flottante** — menu des modes de capture (disposition **A** : pill
   horizontale haut-centrée, glassmorphism sombre).
3. **Aperçu flottant** — actions post-capture, proche de la capture.
4. **Éditeur** — plein cadre, annotation de la capture (ouvert depuis l'aperçu
   ou depuis la bibliothèque).

> Le détail visuel (composants, espacements, palette) relève de la **Phase 3 —
> Conception**.

---

## 6. Réglages (v1)

- **Dossier de sauvegarde** (par défaut : `Images/ScreenCapt`).
- **Format d'export par défaut** : PNG / JPEG / WebP.
- **Raccourcis clavier globaux** configurables (un par mode).

---

## 7. Hors périmètre explicite (v1)

Pour éviter la dérive fonctionnelle, ne sont **pas** retenus :

- Enregistrement **vidéo / GIF**.
- **OCR** (extraction de texte des images).
- **Upload / partage en ligne** (aucun cloud ; local-first).
- **Thème clair** (sombre uniquement pour l'instant).
- Capture **défilante** en v1 (prévue SP4).

---

## 8. Aperçu architectural (indicatif — à figer en Phase 2)

> ⚠️ Volontairement **non figé** ici : c'est l'objet de la Phase 2.

- **Frontend React** : fenêtres (accueil, bibliothèque, préférences), overlay de
  sélection, aperçu flottant, éditeur.
- **Backend Rust (Tauri 2)** : moteur de capture, raccourcis globaux, tray,
  presse-papier, E/S fichiers, index de la bibliothèque (base locale).
- **IPC** : transfert des images via **fichiers temporaires / protocole
  d'assets**, jamais en base64 (payloads trop volumineux).

Pistes à évaluer en Phase 2 (avec avantages/inconvénients) :

- Capture écran : **DXGI Desktop Duplication** vs **GDI (BitBlt)**.
- Capture fenêtre : **Windows.Graphics.Capture (WinRT)** vs **PrintWindow**.
- Overlay de sélection : WebView transparente vs fenêtre native.
- Stockage bibliothèque : base locale (SQLite) vs index sur le système de fichiers.

---

## 9. Roadmap haut niveau

| Phase | Objet | Statut |
|---|---|---|
| 1 | Brainstorming (ce document) | ✅ Validé |
| 2 | Analyse technique (API Windows, crates Rust, approches) | À venir |
| 3 | Conception (organisation, interfaces, front/back) | À venir |
| 4 | Roadmap détaillée (étapes petites, testables) | À venir |
| 5 | Développement (après accord explicite) | À venir |

---

## 10. Gestion de version

- Dépôt **GitHub privé** (compte **DjoAHP**), à créer **après la première
  implémentation** fonctionnelle.
- Stratégie : **une branche distante dédiée par modification future** → PR vers `main`.
- Un dépôt **Git local** est initialisé dès maintenant pour versionner la
  documentation et le code.

---

## 11. Points ouverts (à trancher en Phase 2/3)

- Choix de la technologie de capture par mode (DXGI / WinRT / GDI).
- Stratégie d'overlay (transparence, multi-écrans, DPI).
- Format et emplacement du stockage de la bibliothèque.
- Gestion fine du **DPI** et du **multi-écrans** (conversions physiques/virtuels).
- Exclusion de la fenêtre ScreenCapt de ses propres captures.
