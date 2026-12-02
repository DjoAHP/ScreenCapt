// Rendu des annotations sur un canvas 2D.
import type { Shape } from "./shapes";

/** Pointe de flèche pleine, proportionnelle à l'épaisseur du trait. */
function drawArrowHead(ctx: CanvasRenderingContext2D, s: Extract<Shape, { type: "arrow" }>): void {
  const angle = Math.atan2(s.y2 - s.y1, s.x2 - s.x1);
  const size = 8 + s.width * 2.5;
  ctx.beginPath();
  ctx.moveTo(s.x2, s.y2);
  ctx.lineTo(
    s.x2 - size * Math.cos(angle - Math.PI / 7),
    s.y2 - size * Math.sin(angle - Math.PI / 7),
  );
  ctx.lineTo(
    s.x2 - size * Math.cos(angle + Math.PI / 7),
    s.y2 - size * Math.sin(angle + Math.PI / 7),
  );
  ctx.closePath();
  ctx.fill();
}

/** Tracé main levée : courbes quadratiques passant par les milieux de segments. */
function drawPolyline(ctx: CanvasRenderingContext2D, s: Extract<Shape, { type: "polyline" }>): void {
  const p = s.points;
  if (p.length === 0) return;
  if (p.length === 1) {
    // Point isolé : petit disque plein.
    ctx.beginPath();
    ctx.arc(p[0].x, p[0].y, s.width / 2, 0, Math.PI * 2);
    ctx.fill();
    return;
  }
  ctx.beginPath();
  ctx.moveTo(p[0].x, p[0].y);
  for (let i = 1; i < p.length - 1; i++) {
    const mx = (p[i].x + p[i + 1].x) / 2;
    const my = (p[i].y + p[i + 1].y) / 2;
    ctx.quadraticCurveTo(p[i].x, p[i].y, mx, my);
  }
  const last = p[p.length - 1];
  ctx.lineTo(last.x, last.y);
  ctx.stroke();
}

/** Dessine une forme (couleur/épaisseur déjà incluses dans la forme). */
export function drawShape(ctx: CanvasRenderingContext2D, s: Shape): void {
  ctx.lineWidth = s.width;
  ctx.strokeStyle = s.color;
  ctx.fillStyle = s.color;
  ctx.lineJoin = "round";
  ctx.lineCap = "round";

  switch (s.type) {
    case "rect":
      ctx.strokeRect(s.x, s.y, s.w, s.h);
      break;
    case "ellipse":
      ctx.beginPath();
      ctx.ellipse(s.x + s.w / 2, s.y + s.h / 2, s.w / 2, s.h / 2, 0, 0, Math.PI * 2);
      ctx.stroke();
      break;
    case "arrow":
      ctx.beginPath();
      ctx.moveTo(s.x1, s.y1);
      ctx.lineTo(s.x2, s.y2);
      ctx.stroke();
      drawArrowHead(ctx, s);
      break;
    case "polyline":
      drawPolyline(ctx, s);
      break;
  }
}

/** Redessine tout : image de fond puis formes (rendu idempotent). */
export function render(
  ctx: CanvasRenderingContext2D,
  image: CanvasImageSource | null,
  shapes: Shape[],
  width: number,
  height: number,
): void {
  ctx.clearRect(0, 0, width, height);
  if (image) ctx.drawImage(image, 0, 0, width, height);
  for (const s of shapes) drawShape(ctx, s);
}
