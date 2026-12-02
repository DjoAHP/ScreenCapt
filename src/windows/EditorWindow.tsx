// Fenêtre `editor` : éditeur d'annotation (SP2a).
//
// Comme l'`overlay`, la fenêtre est PRÉCHARGÉE (cachée) au démarrage : le
// composant se monte une fois. On (re)charge donc l'image à chaque ouverture via
// l'événement `editor-opened` émis par le backend.
import {
  useCallback,
  useEffect,
  useRef,
  useState,
  type PointerEvent as ReactPointerEvent,
} from "react";
import { convertFileSrc } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { copyEditedImage, hideEditor, saveEditedImage } from "../lib/tauri";
import { fireAndForget } from "../lib/async";
import {
  COLORS,
  WIDTHS,
  isDegenerate,
  makeShape,
  textSize,
  type Point,
  type Shape,
  type ToolId,
} from "../lib/editor/shapes";
import { render } from "../lib/editor/draw";

/** Profondeur maximale de l'historique Annuler/Rétablir. */
const UNDO_LIMIT = 50;

/** Coordonnées pointeur (CSS) → coordonnées NATIVES de l'image (canvas). */
function toNativePoint(canvas: HTMLCanvasElement, clientX: number, clientY: number): Point {
  const rect = canvas.getBoundingClientRect();
  return {
    x: (clientX - rect.left) * (canvas.width / rect.width),
    y: (clientY - rect.top) * (canvas.height / rect.height),
  };
}

/** Icônes des outils (traits SVG, sans dépendance). */
const TOOLS: { id: ToolId; label: string; d: string }[] = [
  { id: "arrow", label: "Flèche", d: "M5 19L19 5M11 5h8v8" },
  { id: "rect", label: "Rectangle", d: "M4 5h16v14H4z" },
  { id: "ellipse", label: "Ellipse", d: "M4 12a8 6 0 1 0 16 0 8 6 0 1 0-16 0" },
  { id: "text", label: "Texte", d: "M5 6h14M12 6v13M9 19h6" },
];

export default function EditorWindow() {
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const dragStart = useRef<Point | null>(null);
  // Empêche `onBlur` de re-valider après un `Entrée`/`Échap` (double dépôt).
  const ignoreBlur = useRef(false);

  const [image, setImage] = useState<HTMLImageElement | null>(null);
  const [shapes, setShapes] = useState<Shape[]>([]);
  const [past, setPast] = useState<Shape[][]>([]);
  const [future, setFuture] = useState<Shape[][]>([]);
  const [draft, setDraft] = useState<Shape | null>(null);
  const [tool, setTool] = useState<ToolId>("arrow");
  const [color, setColor] = useState<string>(COLORS[0]);
  const [width, setWidth] = useState<number>(WIDTHS[0]);
  const [text, setText] = useState<{ x: number; y: number; value: string } | null>(null);
  const [saved, setSaved] = useState("");

  const imgW = image?.naturalWidth ?? 0;
  const imgH = image?.naturalHeight ?? 0;

  // Chargement de l'image à chaque ouverture.
  useEffect(() => {
    const unlisten = listen<string>("editor-opened", (event) => {
      const img = new Image();
      img.onload = () => {
        const canvas = canvasRef.current;
        if (canvas) {
          canvas.width = img.naturalWidth;
          canvas.height = img.naturalHeight;
        }
        setImage(img);
        setShapes([]);
        setPast([]);
        setFuture([]);
        setDraft(null);
        setText(null);
        setSaved("");
      };
      img.src = convertFileSrc(event.payload);
    });
    return () => {
      fireAndForget(unlisten.then((off) => off()));
    };
  }, []);

  // Rendu : image + formes validées + forme en cours.
  useEffect(() => {
    const canvas = canvasRef.current;
    const ctx = canvas?.getContext("2d");
    if (!canvas || !ctx) return;
    render(ctx, image, draft ? [...shapes, draft] : shapes, canvas.width, canvas.height);
  }, [image, shapes, draft]);

  const commit = useCallback(
    (shape: Shape) => {
      setPast((prev) => [...prev, shapes].slice(-UNDO_LIMIT));
      setFuture([]);
      setShapes((prev) => [...prev, shape]);
    },
    [shapes],
  );

  const undo = useCallback(() => {
    if (past.length === 0) return;
    const previous = past[past.length - 1];
    setPast(past.slice(0, -1));
    setFuture([...future, shapes]);
    setShapes(previous);
  }, [past, future, shapes]);

  const redo = useCallback(() => {
    if (future.length === 0) return;
    const next = future[future.length - 1];
    setFuture(future.slice(0, -1));
    setPast([...past, shapes]);
    setShapes(next);
  }, [past, future, shapes]);

  const onPointerDown = useCallback(
    (e: ReactPointerEvent<HTMLCanvasElement>) => {
      if (!image) return;
      const p = toNativePoint(e.currentTarget, e.clientX, e.clientY);
      if (tool === "text") {
        setText({ x: p.x, y: p.y, value: "" });
        return;
      }
      e.currentTarget.setPointerCapture(e.pointerId);
      dragStart.current = p;
      setDraft(makeShape(tool, color, width, p, p));
    },
    [image, tool, color, width],
  );

  const onPointerMove = useCallback(
    (e: ReactPointerEvent<HTMLCanvasElement>) => {
      if (!dragStart.current) return;
      const p = toNativePoint(e.currentTarget, e.clientX, e.clientY);
      setDraft(makeShape(tool, color, width, dragStart.current, p));
    },
    [tool, color, width],
  );

  const onPointerUp = useCallback(
    (e: ReactPointerEvent<HTMLCanvasElement>) => {
      if (!dragStart.current) return;
      const p = toNativePoint(e.currentTarget, e.clientX, e.clientY);
      const shape = makeShape(tool, color, width, dragStart.current, p);
      dragStart.current = null;
      setDraft(null);
      if (!isDegenerate(shape)) commit(shape);
    },
    [tool, color, width, commit],
  );

  const commitText = useCallback(() => {
    if (!text) return;
    const value = text.value.trim();
    if (value) {
      commit({
        type: "text",
        color,
        width,
        x: text.x,
        y: text.y,
        text: value,
        size: textSize(width),
      });
    }
    setText(null);
  }, [text, color, width, commit]);

  // Raccourcis : Ctrl+Z / Ctrl+Y / Échap.
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (text) return; // le champ texte gère ses propres touches
      const key = e.key.toLowerCase();
      if (e.ctrlKey && key === "z" && !e.shiftKey) {
        e.preventDefault();
        undo();
      } else if (e.ctrlKey && (key === "y" || (key === "z" && e.shiftKey))) {
        e.preventDefault();
        redo();
      } else if (e.key === "Escape") {
        fireAndForget(hideEditor());
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [text, undo, redo]);

  const toPngBytes = useCallback(async (): Promise<Uint8Array> => {
    const canvas = canvasRef.current;
    if (!canvas) throw new Error("Canvas indisponible.");
    const blob = await new Promise<Blob>((resolve) =>
      canvas.toBlob((b) => resolve(b as Blob), "image/png"),
    );
    return new Uint8Array(await blob.arrayBuffer());
  }, []);

  const onCopy = useCallback(async () => {
    try {
      await copyEditedImage(await toPngBytes());
      setSaved("Copié ✓");
    } catch (e) {
      setSaved(`Échec : ${e}`);
    }
  }, [toPngBytes]);

  const onSave = useCallback(async () => {
    try {
      const dest = await saveEditedImage(await toPngBytes());
      const name = dest.split(/[\\/]/).pop() ?? dest;
      setSaved(`Enregistré ✓ ${name}`);
    } catch (e) {
      setSaved(`Échec : ${e}`);
    }
  }, [toPngBytes]);

  return (
    <div className="flex h-screen flex-col bg-canvas text-ink">
      {/* Barre d'outils */}
      <div className="flex flex-wrap items-center gap-2 border-b border-line bg-surface px-3 py-2">
        {TOOLS.map((t) => (
          <button
            key={t.id}
            type="button"
            title={t.label}
            aria-label={t.label}
            aria-pressed={tool === t.id}
            onClick={() => setTool(t.id)}
            className={`flex h-8 w-8 items-center justify-center rounded-lg border transition ${
              tool === t.id
                ? "border-accent/45 bg-accent/15 text-accent"
                : "border-line bg-white/5 text-muted hover:bg-white/10"
            }`}
          >
            <svg
              viewBox="0 0 24 24"
              className="h-4 w-4"
              fill="none"
              stroke="currentColor"
              strokeWidth={1.6}
              strokeLinecap="round"
              strokeLinejoin="round"
            >
              <path d={t.d} />
            </svg>
          </button>
        ))}

        <span className="mx-1 h-6 w-px bg-line" />

        {COLORS.map((c) => (
          <button
            key={c}
            type="button"
            title={`Couleur ${c}`}
            aria-label={`Couleur ${c}`}
            aria-pressed={color === c}
            onClick={() => setColor(c)}
            style={{ background: c }}
            className={`h-5 w-5 rounded-md border-2 transition ${
              color === c ? "border-white" : "border-white/20"
            }`}
          />
        ))}

        <span className="mx-1 h-6 w-px bg-line" />

        {WIDTHS.map((w) => (
          <button
            key={w}
            type="button"
            title={`Épaisseur ${w}`}
            aria-label={`Épaisseur ${w}`}
            aria-pressed={width === w}
            onClick={() => setWidth(w)}
            className={`flex h-8 w-8 items-center justify-center rounded-lg border transition ${
              width === w
                ? "border-accent/45 bg-accent/15"
                : "border-line bg-white/5 hover:bg-white/10"
            }`}
          >
            <span className="rounded-full bg-ink" style={{ width: w * 3, height: w * 3 }} />
          </button>
        ))}

        <span className="mx-1 h-6 w-px bg-line" />

        <button
          type="button"
          onClick={undo}
          disabled={past.length === 0}
          aria-label="Annuler"
          title="Annuler (Ctrl+Z)"
          className="flex h-8 w-8 items-center justify-center rounded-lg border border-line bg-white/5 text-muted transition hover:bg-white/10 disabled:opacity-40"
        >
          <svg
            viewBox="0 0 24 24"
            className="h-4 w-4"
            fill="none"
            stroke="currentColor"
            strokeWidth={1.6}
            strokeLinecap="round"
            strokeLinejoin="round"
          >
            <polyline points="9 7 4 12 9 17" />
            <path d="M4 12h11a5 5 0 0 1 0 10h-2" />
          </svg>
        </button>
        <button
          type="button"
          onClick={redo}
          disabled={future.length === 0}
          aria-label="Rétablir"
          title="Rétablir (Ctrl+Y)"
          className="flex h-8 w-8 items-center justify-center rounded-lg border border-line bg-white/5 text-muted transition hover:bg-white/10 disabled:opacity-40"
        >
          <svg
            viewBox="0 0 24 24"
            className="h-4 w-4"
            fill="none"
            stroke="currentColor"
            strokeWidth={1.6}
            strokeLinecap="round"
            strokeLinejoin="round"
          >
            <polyline points="15 7 20 12 15 17" />
            <path d="M20 12H9a5 5 0 0 0 0 10h2" />
          </svg>
        </button>
      </div>

      {/* Zone canvas (damier discret comme la maquette) */}
      <div className="flex flex-1 items-center justify-center overflow-hidden bg-canvas p-4 [background-image:repeating-conic-gradient(#0f1218_0%_25%,#131722_0%_50%)] [background-size:22px_22px]">
        <div className="relative inline-block max-h-full max-w-full">
          <canvas
            ref={canvasRef}
            onPointerDown={onPointerDown}
            onPointerMove={onPointerMove}
            onPointerUp={onPointerUp}
            className={`block max-h-full max-w-full rounded-md border border-line shadow-2xl ${
              image ? "" : "hidden"
            }`}
            style={{ cursor: tool === "text" ? "text" : "crosshair", touchAction: "none" }}
          />
          {!image && <span className="text-muted">Chargement…</span>}
          {text && (
            <input
              autoFocus
              value={text.value}
              onChange={(e) => setText({ ...text, value: e.target.value })}
              onKeyDown={(e) => {
                if (e.key === "Enter") {
                  ignoreBlur.current = true;
                  commitText();
                } else if (e.key === "Escape") {
                  ignoreBlur.current = true;
                  setText(null);
                }
              }}
              onBlur={() => {
                if (ignoreBlur.current) {
                  ignoreBlur.current = false;
                  return;
                }
                commitText();
              }}
              className="absolute min-w-24 border-none bg-transparent font-semibold outline-none"
              style={{
                left: `${(text.x / imgW) * 100}%`,
                top: `${(text.y / imgH) * 100}%`,
                color,
                fontSize: textSize(width),
                textShadow: "0 1px 3px rgba(0,0,0,.6)",
              }}
            />
          )}
        </div>
      </div>

      {/* Pied de page */}
      <div className="flex items-center justify-between border-t border-line bg-surface px-3 py-2 text-[11px] text-muted">
        <span>{imgW > 0 ? `${imgW} × ${imgH}` : "Aucune image"}</span>
        <div className="flex items-center gap-2">
          {saved && <span className="mr-1 text-success">{saved}</span>}
          <button
            type="button"
            onClick={() => fireAndForget(hideEditor())}
            className="rounded-[10px] border border-line bg-white/5 px-3 py-1.5 text-[12px] font-semibold text-ink transition hover:bg-white/10"
          >
            Fermer
          </button>
          <button
            type="button"
            onClick={() => fireAndForget(onCopy())}
            disabled={!image}
            className="rounded-[10px] border border-line bg-white/5 px-3 py-1.5 text-[12px] font-semibold text-ink transition hover:bg-white/10 disabled:opacity-40"
          >
            Copier
          </button>
          <button
            type="button"
            onClick={() => fireAndForget(onSave())}
            disabled={!image}
            className="rounded-[10px] bg-accent px-3 py-1.5 text-[12px] font-semibold text-canvas transition hover:brightness-110 disabled:opacity-40"
          >
            Enregistrer
          </button>
        </div>
      </div>
    </div>
  );
}
