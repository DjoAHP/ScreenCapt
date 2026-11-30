# ScreenCapt — Phase 3.2 : Design system

- **Date** : 2026-11-30
- **Statut** : Validé (Phase 3.2)
- **Objet** : fondations visuelles (couleurs, verre, typographie, formes, composants).

---

## Principe

Socle **sombre**, contemporain, inspiré du **glassmorphism** : fond noir bleuté,
**surfaces translucides** avec flou d'arrière-plan, **fine bordure claire**,
ombres douces. Lisibilité et contraste privilégiés (accessibilité).

## A. Palette

| Rôle | Valeur | Usage |
|---|---|---|
| Fond | `#0B0D12` | Arrière-plan principal |
| Surface | `#14171F` | Panneaux, cartes opaques |
| Surface élevée | `#1B1F2A` | Éléments surélevés, champs |
| Verre | `rgba(255,255,255,.08)` | Cartes/panneaux translucides |
| Bordure | `rgba(255,255,255,.14)` | Contours, séparateurs |
| Texte I | `#E7EAF3` | Texte principal |
| Texte II | `#9AA3B5` | Texte secondaire, métadonnées |
| **Accent** | **`#22C3E6`** (Cyan) | Boutons, éléments actifs, focus |
| Succès | `#34D399` | Confirmations (copie, save) |
| Attention | `#FBBF24` | Avertissements |
| Erreur | `#F87171` | Erreurs, annulation |

## B. Glassmorphism

```
background: rgba(255,255,255,.07);
backdrop-filter: blur(16px);        /* supporté nativement par WebView2 */
border: 1px solid rgba(255,255,255,.16);
border-radius: 16px;
box-shadow: 0 12px 40px rgba(0,0,0,.5),
            inset 0 1px 0 rgba(255,255,255,.14);
```

## C. Typographie

- Police : `system-ui` (fallback `-apple-system`, `Segoe UI`). **Inter** envisagée
  plus tard comme police d'accompagnement.
- Échelle : **Display** ~26 px / 700 · **H2** ~18 px / 600 · **Corps** ~13 px ·
  **Légende** ~11 px (`#9AA3B5`).

## D. Rayons & espacements

- Rayons : **8 · 12 · 16 · pill 999**.
- Espacements : base **4 px** → 4 · 8 · 12 · 16 · 24.

## E. Composants (v1)

- **Bouton primaire** : fond accent (`#22C3E6`), texte foncé/clair, radius 10.
- **Bouton fantôme** : fond verre, bordure claire.
- **Bouton icône** : cercle en verre.
- **Champ de saisie** : fond verre, bordure claire, focus accent.
- **Carte** : surface/verre, radius 12–16.
- **Badge** : pilule colorée (ex. « Copié ✓ » en succès).

## F. Notes

- `backdrop-filter` est supporté par **WebView2** (Chromium) sur Windows → le
  glassmorphism est fiable côté Tauri.
- Conserver un **contraste** suffisant texte/fond (viser WCAG AA sur le texte
  principal).
- L'accent cyan sert aux **boutons**, **éléments actifs** et **surbrillances**
  (sélection, focus, poignées de l'overlay).
