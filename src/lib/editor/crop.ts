// Recadrage (SP2b) : géométrie pure + production de la nouvelle image.
import { shapeBBox, translateShapes, type Point, type Shape } from "./shapes";

export interface CropRect {
  x: number;
  y: number;
  w: number;
  h: number;
}

/** Poignée active lors d'un glisser de recadrage. */
export type CropHandle = "move" | "n" | "s" | "e" | "w" | "nw" | "ne" | "sw" | "se";

/** Taille minimale d'un cadre (px natifs). */
export const MIN_CROP = 16;

/** Cadre initial : toute l'image. */
export function defaultCropRect(iw: number, ih: number): CropRect {
  return { x: 0, y: 0, w: iw, h: ih };
}

/** Borne un cadre dans l'image et impose une taille minimale `min`. */
export function clampCropRect(r: CropRect, iw: number, ih: number, min = MIN_CROP): CropRect {
  const w = Math.max(min, Math.min(r.w, iw));
  const h = Math.max(min, Math.min(r.h, ih));
  const x = Math.max(0, Math.min(r.x, iw - w));
  const y = Math.max(0, Math.min(r.y, ih - h));
  return { x, y, w, h };
}

/** Quelle poignée le point `p` (natif) touche-t-il ? `tol` = tolérance native. */
export function cropHit(rect: CropRect, p: Point, tol: number): CropHandle | null {
  const nearL = Math.abs(p.x - rect.x) <= tol;
  const nearR = Math.abs(p.x - (rect.x + rect.w)) <= tol;
  const nearT = Math.abs(p.y - rect.y) <= tol;
  const nearB = Math.abs(p.y - (rect.y + rect.h)) <= tol;
  const inX = p.x >= rect.x - tol && p.x <= rect.x + rect.w + tol;
  const inY = p.y >= rect.y - tol && p.y <= rect.y + rect.h + tol;
  if (!inX || !inY) return null;
  const v = nearT ? "n" : nearB ? "s" : "";
  const h = nearL ? "w" : nearR ? "e" : "";
  if (v || h) return (v + h) as CropHandle;
  const inside =
    p.x > rect.x && p.x < rect.x + rect.w && p.y > rect.y && p.y < rect.y + rect.h;
  return inside ? "move" : null;
}

/**
 * Applique un déplacement/redimensionnement de cadre. `dx`/`dy` sont des
 * déplacements **depuis le cadre de départ** ; `start` est ce cadre de départ.
 */
export function moveCropRect(
  start: CropRect,
  mode: CropHandle,
  dx: number,
  dy: number,
  iw: number,
  ih: number,
  min = MIN_CROP,
): CropRect {
  let { x, y, w, h } = start;
  if (mode === "move") {
    x += dx;
    y += dy;
  } else {
    if (mode.includes("w")) {
      const nx = x + dx;
      w += x - nx;
      x = nx;
    }
    if (mode.includes("e")) w += dx;
    if (mode.includes("n")) {
      const ny = y + dy;
      h += y - ny;
      y = ny;
    }
    if (mode.includes("s")) h += dy;
  }
  // Normalise les dimensions négatives (poignée franchie).
  if (w < 0) {
    x += w;
    w = -w;
  }
  if (h < 0) {
    y += h;
    h = -h;
  }
  return clampCropRect({ x, y, w, h }, iw, ih, min);
}

/**
 * Décale les annotations après recadrage (`-x`, `-y`) et retire celles dont la
 * boîte englobante n'intersecte plus le cadre. Les formes à cheval sur le bord
 * sont conservées (le canvas les rognera au rendu).
 */
export function cropShapes(shapes: Shape[], r: CropRect): Shape[] {
  return translateShapes(shapes, -r.x, -r.y).filter((s) => {
    const b = shapeBBox(s);
    return b.x + b.w > 0 && b.y + b.h > 0 && b.x < r.w && b.y < r.h;
  });
}

/** Découpe réellement l'image (repli canvas si `createImageBitmap` échoue). */
export async function cropImage(
  source: CanvasImageSource,
  r: CropRect,
): Promise<{ source: CanvasImageSource; width: number; height: number }> {
  const x = Math.round(r.x);
  const y = Math.round(r.y);
  const w = Math.round(r.w);
  const h = Math.round(r.h);
  if (typeof createImageBitmap === "function") {
    try {
      const bitmap = await createImageBitmap(source as ImageBitmapSource, x, y, w, h);
      return { source: bitmap, width: w, height: h };
    } catch {
      // repli ci-dessous
    }
  }
  const canvas = document.createElement("canvas");
  canvas.width = w;
  canvas.height = h;
  const ctx = canvas.getContext("2d");
  if (!ctx) throw new Error("Canvas 2D indisponible.");
  ctx.drawImage(source, x, y, w, h, 0, 0, w, h);
  return { source: canvas, width: w, height: h };
}
