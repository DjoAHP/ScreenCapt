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
    case "text":
      ctx.font = `600 ${s.size}px system-ui, sans-serif`;
      ctx.textBaseline = "top";
      ctx.fillText(s.text, s.x, s.y);
      break;
    case "arrow":
      ctx.beginPath();
      ctx.moveTo(s.x1, s.y1);
      ctx.lineTo(s.x2, s.y2);
      ctx.stroke();
      drawArrowHead(ctx, s);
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
