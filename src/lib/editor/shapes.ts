// Modèle vectoriel des annotations (SP2a) + géométrie pure.
// Les formes sont stockées en coordonnées NATIVES de l'image ; l'affichage seul
// est mis à l'échelle.

/** Outils disponibles en SP2a (SP2b ajoutera Stylo/Recadrage). */
export type ToolId = "arrow" | "rect" | "ellipse" | "text";

interface Base {
  color: string;
  /** Épaisseur du trait (2 | 4 | 6). */
  width: number;
}

export interface ArrowShape extends Base {
  type: "arrow";
  x1: number;
  y1: number;
  x2: number;
  y2: number;
}
export interface RectShape extends Base {
  type: "rect";
  x: number;
  y: number;
  w: number;
  h: number;
}
export interface EllipseShape extends Base {
  type: "ellipse";
  x: number;
  y: number;
  w: number;
  h: number;
}
export interface TextShape extends Base {
  type: "text";
  x: number;
  y: number;
  text: string;
  size: number;
}

export type Shape = ArrowShape | RectShape | EllipseShape | TextShape;

export interface Point {
  x: number;
  y: number;
}

/** Palette de l'éditeur (cyan = accent par défaut). */
export const COLORS = ["#22C3E6", "#F87171", "#FBBF24", "#E7EAF3", "#34D399"] as const;

/** Épaisseurs proposées. */
export const WIDTHS = [2, 4, 6] as const;

/** Taille du texte dérivée de l'épaisseur (évite un réglage séparé en SP2a). */
export function textSize(width: number): number {
  return 14 + (width - 2) * 4;
}

/** Boîte normalisée à partir de deux coins (gère un glisser « à l'envers »). */
export function normalizeRect(a: Point, b: Point): { x: number; y: number; w: number; h: number } {
  return {
    x: Math.min(a.x, b.x),
    y: Math.min(a.y, b.y),
    w: Math.abs(b.x - a.x),
    h: Math.abs(b.y - a.y),
  };
}

/** Construit la forme correspondant à l'outil, du point `a` au point `b`. */
export function makeShape(tool: ToolId, color: string, width: number, a: Point, b: Point): Shape {
  if (tool === "arrow") {
    return { type: "arrow", color, width, x1: a.x, y1: a.y, x2: b.x, y2: b.y };
  }
  const r = normalizeRect(a, b);
  return tool === "rect"
    ? { type: "rect", color, width, ...r }
    : { type: "ellipse", color, width, ...r };
}

/** Vrai pour une forme trop petite pour être intentionnelle (clic parasite). */
export function isDegenerate(s: Shape): boolean {
  switch (s.type) {
    case "arrow":
      return Math.hypot(s.x2 - s.x1, s.y2 - s.y1) < 4;
    case "rect":
    case "ellipse":
      return s.w < 3 || s.h < 3;
    case "text":
      return s.text.trim().length === 0;
  }
}
