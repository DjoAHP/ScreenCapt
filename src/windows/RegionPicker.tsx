// Sélecteur de zone (jalon G) : l'écran gelé en fond, un rectangle au glisser.
//
// Le backend a capturé le moniteur AVANT d'afficher cet overlay : on affiche
// donc une image figée plein cadre et on ne fait que dessiner la sélection.
// Les coordonnées manipulées ici sont LOGIQUES (CSS) ; la conversion vers les
// pixels physiques de l'image est faite côté Rust (`region::normalize_rect`).
import { useEffect, useState } from "react";
import { convertFileSrc } from "@tauri-apps/api/core";
import { cancelPick, confirmRegion, type RegionInfo } from "../lib/tauri";
import { fireAndForget } from "../lib/async";

/** Rectangle en pixels logiques (CSS) de l'overlay. */
interface Box {
  x: number;
  y: number;
  width: number;
  height: number;
}

/** Taille physique minimale — doit rester cohérente avec `region::MIN_SIDE`. */
const MIN_SIDE = 4;

/** Rectangle normalisé à partir de deux points (ordre indifférent). */
function normalize(a: { x: number; y: number }, b: { x: number; y: number }): Box {
  return {
    x: Math.min(a.x, b.x),
    y: Math.min(a.y, b.y),
    width: Math.abs(b.x - a.x),
    height: Math.abs(b.y - a.y),
  };
}

export default function RegionPicker({ info }: { info: RegionInfo }) {
  const [start, setStart] = useState<{ x: number; y: number } | null>(null);
  const [box, setBox] = useState<Box | null>(null);

  // `Échap` annule.
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") fireAndForget(cancelPick());
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

  function onMouseDown(e: React.MouseEvent) {
    if (e.button !== 0) return;
    const p = { x: e.clientX, y: e.clientY };
    setStart(p);
    setBox({ x: p.x, y: p.y, width: 0, height: 0 });
  }

  function onMouseMove(e: React.MouseEvent) {
    if (!start) return;
    setBox(normalize(start, { x: e.clientX, y: e.clientY }));
  }

  function onMouseUp(e: React.MouseEvent) {
    if (!start || e.button !== 0) return;
    const b = normalize(start, { x: e.clientX, y: e.clientY });
    const end = { x: e.clientX, y: e.clientY };
    setStart(null);
    setBox(null);

    // Trop petit (px physiques) : clic accidentel, on laisse l'overlay ouvert.
    if (b.width * info.scale < MIN_SIDE || b.height * info.scale < MIN_SIDE) return;

    fireAndForget(confirmRegion({ x0: start.x, y0: start.y, x1: end.x, y1: end.y }));
  }

  const dims =
    box && box.width > 0 && box.height > 0
      ? `${Math.round(box.width * info.scale)} × ${Math.round(box.height * info.scale)} px`
      : "";

  return (
    <div
      className="fixed inset-0 cursor-crosshair select-none"
      onMouseDown={onMouseDown}
      onMouseMove={onMouseMove}
      onMouseUp={onMouseUp}
      onContextMenu={(e) => {
        e.preventDefault();
        fireAndForget(cancelPick());
      }}
    >
      <img
        src={convertFileSrc(info.path)}
        alt=""
        draggable={false}
        className="pointer-events-none absolute inset-0 h-full w-full object-fill"
      />

      {box && box.width > 0 && box.height > 0 ? (
        <div
          className="pointer-events-none absolute rounded-[3px] outline-2 outline-accent"
          style={{
            left: box.x,
            top: box.y,
            width: box.width,
            height: box.height,
            boxShadow: "0 0 0 9999px rgba(0, 0, 0, 0.45)",
          }}
        >
          {dims && (
            <span className="absolute -top-7 left-0 rounded-md bg-accent px-2 py-0.5 text-[12px] font-semibold text-canvas">
              {dims}
            </span>
          )}
        </div>
      ) : (
        <div className="pointer-events-none absolute inset-0 bg-black/35" />
      )}
    </div>
  );
}
