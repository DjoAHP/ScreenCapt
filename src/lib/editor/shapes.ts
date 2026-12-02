// Modèle vectoriel des annotations (SP2a) + géométrie pure.
// Les formes sont stockées en coordonnées NATIVES de l'image ; l'affichage seul
// est mis à l'échelle.

/** Outils « à deux points » (glisser du point A au point B). */
export type TwoPointTool = "arrow" | "rect" | "ellipse";
/** Tous les outils (dessin + navigation). */
export type ToolId = TwoPointTool | "pen" | "hand";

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
/** Tracé main levée : suite de points (coordonnées natives), lissée au rendu. */
export interface PolylineShape extends Base {
  type: "polyline";
  points: Point[];
}
export type Shape = ArrowShape | RectShape | EllipseShape | PolylineShape;

export interface Point {
  x: number;
  y: number;
}

/** Palette de l'éditeur (cyan = accent par défaut). */
export const COLORS = ["#22C3E6", "#F87171", "#FBBF24", "#E7EAF3", "#34D399"] as const;

/** Épaisseurs proposées. */
export const WIDTHS = [2, 4, 6] as const;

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
export function makeShape(tool: TwoPointTool, color: string, width: number, a: Point, b: Point): Shape {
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
    case "polyline": {
      if (s.points.length < 2) return true;
      let len = 0;
      for (let i = 1; i < s.points.length; i++) {
        len += Math.hypot(
          s.points[i].x - s.points[i - 1].x,
          s.points[i].y - s.points[i - 1].y,
        );
      }
      return len < 4;
    }
  }
}

/** Construit une polyligne (stylo). */
export function makePolyline(color: string, width: number, points: Point[]): PolylineShape {
  return { type: "polyline", color, width, points };
}

/** Décale une forme de (dx, dy) — coordonnées natives. */
export function translateShape(s: Shape, dx: number, dy: number): Shape {
  switch (s.type) {
    case "arrow":
      return { ...s, x1: s.x1 + dx, y1: s.y1 + dy, x2: s.x2 + dx, y2: s.y2 + dy };
    case "rect":
    case "ellipse":
      return { ...s, x: s.x + dx, y: s.y + dy };
    case "polyline":
      return { ...s, points: s.points.map((p) => ({ x: p.x + dx, y: p.y + dy })) };
  }
}

/** Décale une liste de formes. */
export function translateShapes(shapes: Shape[], dx: number, dy: number): Shape[] {
  return shapes.map((s) => translateShape(s, dx, dy));
}

/** Boîte englobante d'une forme (coordonnées natives). */
export function shapeBBox(s: Shape): { x: number; y: number; w: number; h: number } {
  switch (s.type) {
    case "arrow": {
      const x = Math.min(s.x1, s.x2);
      const y = Math.min(s.y1, s.y2);
      return { x, y, w: Math.abs(s.x2 - s.x1), h: Math.abs(s.y2 - s.y1) };
    }
    case "rect":
    case "ellipse":
      return { x: s.x, y: s.y, w: s.w, h: s.h };
    case "polyline": {
      const xs = s.points.map((p) => p.x);
      const ys = s.points.map((p) => p.y);
      const x = Math.min(...xs);
      const y = Math.min(...ys);
      return { x, y, w: Math.max(...xs) - x, h: Math.max(...ys) - y };
    }
  }
}
