// Historique Annuler/Rétablir de l'éditeur (SP2b).
//
// L'état est un INSTANTANÉ complet : image + annotations. Cela permet au
// recadrage (qui change l'image de base) d'être annulable par le MÊME mécanisme
// que la pose d'une forme — sans journal de commandes.
import type { Shape } from "./shapes";

/** Instantané complet de l'éditeur. */
export interface EditorState {
  /** Image de fond : `HTMLImageElement` au chargement, `ImageBitmap` après recadrage. */
  image: CanvasImageSource | null;
  /** Largeur native (px). */
  width: number;
  /** Hauteur native (px). */
  height: number;
  /** Annotations, en coordonnées natives. */
  shapes: Shape[];
}

export interface History {
  present: EditorState;
  past: EditorState[];
  future: EditorState[];
}

/** Profondeur maximale de l'historique. */
export const UNDO_LIMIT = 50;

/** Historique initial (aucun passé, aucun futur). */
export function initHistory(state: EditorState): History {
  return { present: state, past: [], future: [] };
}

/**
 * Empile un nouvel état :
 * - l'état courant part dans `past` (borné à `UNDO_LIMIT`) ;
 * - `future` est vidé (une nouvelle action invalide le « rétablir »).
 */
export function pushHistory(h: History, next: EditorState): History {
  return {
    present: next,
    past: [...h.past, h.present].slice(-UNDO_LIMIT),
    future: [],
  };
}

/** Annule : l'état courant part dans `future`, on dépile `past`. */
export function undo(h: History): History {
  if (h.past.length === 0) return h;
  const previous = h.past[h.past.length - 1];
  return {
    present: previous,
    past: h.past.slice(0, -1),
    future: [...h.future, h.present],
  };
}

/** Rétablit : l'état courant part dans `past`, on dépile `future`. */
export function redo(h: History): History {
  if (h.future.length === 0) return h;
  const next = h.future[h.future.length - 1];
  return {
    present: next,
    past: [...h.past, h.present].slice(-UNDO_LIMIT),
    future: h.future.slice(0, -1),
  };
}
