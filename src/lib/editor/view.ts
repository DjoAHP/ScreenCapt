// Zoom & déplacement (SP2b) — logique PURE, aucune dépendance au DOM.
//
// Repère du pan : l'image est centrée dans la zone ; `panX`/`panY` expriment le
// décalage de son centre par rapport au centre de la zone (px CSS).
import type { Point } from "./shapes";

export const MIN_ZOOM = 0.1; // 10 %
export const MAX_ZOOM = 8; // 800 %
/** Facteur multiplicatif par cran de molette. */
export const ZOOM_STEP = 1.1;

export interface View {
  /** Échelle (1 = 100 %). */
  zoom: number;
  panX: number;
  panY: number;
}

export function clampZoom(zoom: number): number {
  return Math.min(MAX_ZOOM, Math.max(MIN_ZOOM, zoom));
}

/**
 * Vue « Ajuster » : l'image entière tient dans la zone (marge `padding`).
 * Ne grossit jamais au-delà de 100 % (une petite capture reste nette).
 */
export function fitView(vw: number, vh: number, iw: number, ih: number, padding = 16): View {
  if (iw <= 0 || ih <= 0 || vw <= 0 || vh <= 0) return { zoom: 1, panX: 0, panY: 0 };
  const zoom = Math.min(1, (vw - 2 * padding) / iw, (vh - 2 * padding) / ih);
  return { zoom: clampZoom(zoom), panX: 0, panY: 0 };
}

/**
 * Zoom « ancré sous le curseur » : le point de l'image situé sous le curseur
 * reste immobile à l'écran. `cursor` est donné **relativement au centre** de la
 * zone (voir l'appelant).
 */
export function zoomAroundCursor(
  v: View,
  nextZoom: number,
  cursor: Point,
  vw: number,
  vh: number,
  iw: number,
  ih: number,
): View {
  const zoom = clampZoom(nextZoom);
  // Point image (px natifs) actuellement sous le curseur.
  const px = (cursor.x - v.panX) / v.zoom;
  const py = (cursor.y - v.panY) / v.zoom;
  // On veut le retrouver au même endroit : pan' = curseur - point * zoom'.
  const moved: View = { zoom, panX: cursor.x - px * zoom, panY: cursor.y - py * zoom };
  return clampPan(moved, vw, vh, iw, ih);
}

/**
 * Borne le déplacement :
 * - image plus petite que la zone → centrée (pan 0) ;
 * - sinon → on peut atteindre les deux bords.
 */
export function clampPan(v: View, vw: number, vh: number, iw: number, ih: number): View {
  const contentW = iw * v.zoom;
  const contentH = ih * v.zoom;
  const maxX = Math.max(0, (contentW - vw) / 2);
  const maxY = Math.max(0, (contentH - vh) / 2);
  return {
    zoom: v.zoom,
    panX: Math.min(maxX, Math.max(-maxX, v.panX)),
    panY: Math.min(maxY, Math.max(-maxY, v.panY)),
  };
}
