// Fenêtre `editor` : éditeur d'annotation (SP2a + SP2b : stylo, recadrage,
// zoom/déplacement).
//
// Comme l'`overlay`, la fenêtre est PRÉCHARGÉE (cachée) au démarrage : le
// composant se monte une fois. On (re)charge donc l'image à chaque ouverture via
// l'événement `editor-opened` émis par le backend.
//
// Le zoom est PUREMENT PRÉSENTATIF : la taille CSS du canvas vaut
// `largeur native × zoom` ; `toNativePoint` et le rendu travaillent toujours en
// coordonnées NATIVES. La netteté de l'export est donc préservée.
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
  makePolyline,
  makeShape,
  type Point,
  type Shape,
  type ToolId,
  type TwoPointTool,
} from "../lib/editor/shapes";
import { render } from "../lib/editor/draw";
import {
  initHistory,
  pushHistory,
  redo as redoHistory,
  undo as undoHistory,
  type EditorState,
  type History,
} from "../lib/editor/history";
import {
  MAX_ZOOM,
  MIN_ZOOM,
  ZOOM_STEP,
  clampPan,
  fitView,
  zoomAroundCursor,
  type View,
} from "../lib/editor/view";
import {
  MIN_CROP,
  clampCropRect,
  cropHit,
  cropImage,
  cropShapes,
  defaultCropRect,
  moveCropRect,
  type CropHandle,
  type CropRect,
} from "../lib/editor/crop";

/** État initial : aucune image, aucune annotation. */
const EMPTY_STATE: EditorState = { image: null, width: 0, height: 0, shapes: [] };

/** Coordonnées pointeur (CSS) → coordonnées NATIVES de l'image (canvas). */
function toNativePoint(canvas: HTMLCanvasElement, clientX: number, clientY: number): Point {
  const rect = canvas.getBoundingClientRect();
  return {
    x: (clientX - rect.left) * (canvas.width / rect.width),
    y: (clientY - rect.top) * (canvas.height / rect.height),
  };
}

/** Point pointeur relatif au CENTRE de la zone (repère du pan et du zoom). */
function toCenterPoint(el: HTMLElement, clientX: number, clientY: number): Point {
  const rect = el.getBoundingClientRect();
  return {
    x: clientX - (rect.left + rect.width / 2),
    y: clientY - (rect.top + rect.height / 2),
  };
}

/** Icônes des outils (traits SVG, sans dépendance). */
const TOOLS: { id: ToolId; label: string; d: string }[] = [
  { id: "arrow", label: "Flèche", d: "M5 19L19 5M11 5h8v8" },
  { id: "rect", label: "Rectangle", d: "M4 5h16v14H4z" },
  { id: "ellipse", label: "Ellipse", d: "M4 12a8 6 0 1 0 16 0 8 6 0 1 0-16 0" },
  { id: "pen", label: "Stylo", d: "M4 20l4-1L20 7l-3-3L5 16l-1 4z" },
  {
    id: "hand",
    label: "Main (déplacer)",
    d: "M18 11V6a2 2 0 0 0-4 0v5M14 10V4a2 2 0 0 0-4 0v2M10 10.5V6a2 2 0 0 0-4 0v8M18 8a2 2 0 1 1 4 0v6a8 8 0 0 1-8 8h-2c-2.8 0-4.5-.86-5.99-2.34l-3.6-3.6a2 2 0 0 1 2.83-2.82L7 15",
  },
];

/** Dessine le cadre de recadrage et ses 8 poignées (coordonnées natives). */
function drawCropOverlay(ctx: CanvasRenderingContext2D, r: CropRect, zoom: number): void {
  const { width: cw, height: ch } = ctx.canvas;
  const lw = Math.max(1, 1.5 / zoom);
  const hs = 9 / zoom;
  ctx.save();
  // Voile semi-opaque hors du cadre (règle pair-impair).
  ctx.fillStyle = "rgba(0,0,0,0.45)";
  ctx.beginPath();
  ctx.rect(0, 0, cw, ch);
  ctx.rect(r.x, r.y, r.w, r.h);
  ctx.fill("evenodd");
  // Cadre.
  ctx.strokeStyle = "rgba(255,255,255,0.95)";
  ctx.lineWidth = lw;
  ctx.strokeRect(r.x, r.y, r.w, r.h);
  // Poignées (grille 3×3 sans le centre).
  const xs = [r.x, r.x + r.w / 2, r.x + r.w];
  const ys = [r.y, r.y + r.h / 2, r.y + r.h];
  ctx.fillStyle = "#ffffff";
  for (const hx of xs) {
    for (const hy of ys) {
      if (hx === xs[1] && hy === ys[1]) continue;
      ctx.fillRect(hx - hs / 2, hy - hs / 2, hs, hs);
    }
  }
  ctx.restore();
}

export default function EditorWindow() {
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const viewportRef = useRef<HTMLDivElement>(null);

  const dragStart = useRef<Point | null>(null); // outils à deux points
  const penDrawing = useRef(false); // stylo : tracé en cours
  const panStart = useRef<{ x: number; y: number; panX: number; panY: number } | null>(null);
  const cropDrag = useRef<{ handle: CropHandle; start: CropRect; x: number; y: number } | null>(
    null,
  );
  const cropApplying = useRef(false); // verrou anti double-application (async)

  const [history, setHistory] = useState<History>(() => initHistory(EMPTY_STATE));
  const [draft, setDraft] = useState<Shape | null>(null);
  const [tool, setTool] = useState<ToolId>("arrow");
  const [color, setColor] = useState<string>(COLORS[0]);
  const [width, setWidth] = useState<number>(WIDTHS[0]);
  const [saved, setSaved] = useState("");
  const [view, setView] = useState<View>({ zoom: 1, panX: 0, panY: 0 });
  const [spaceDown, setSpaceDown] = useState(false);
  const [cropMode, setCropMode] = useState(false);
  const [cropRect, setCropRect] = useState<CropRect | null>(null);

  const { image, width: imgW, height: imgH, shapes } = history.present;
  const canUndo = history.past.length > 0;
  const canRedo = history.future.length > 0;

  // Chargement de l'image à chaque ouverture.
  useEffect(() => {
    const unlisten = listen<string>("editor-opened", (event) => {
      const img = new Image();
      // L'image est servie par le protocole `asset`, à une origine DIFFÉRENTE
      // de la page. Sans `crossOrigin`, le navigateur la traite comme une
      // ressource opaque : le canvas devient « souillé » et `toBlob`
      // (Copier/Enregistrer) lève une SecurityError. Le protocole renvoie
      // `Access-Control-Allow-Origin` = origine de la page, donc une requête
      // CORS anonyme est acceptée et le canvas reste exportable.
      img.crossOrigin = "anonymous";
      img.onload = () => {
        const canvas = canvasRef.current;
        if (canvas) {
          canvas.width = img.naturalWidth;
          canvas.height = img.naturalHeight;
        }
        // La vue repart toujours « Ajuster » à l'ouverture.
        const el = viewportRef.current;
        if (el) {
          setView(fitView(el.clientWidth, el.clientHeight, img.naturalWidth, img.naturalHeight));
        }
        setHistory(
          initHistory({
            image: img,
            width: img.naturalWidth,
            height: img.naturalHeight,
            shapes: [],
          }),
        );
        setDraft(null);
        setSaved("");
        setCropMode(false);
        setCropRect(null);
      };
      img.src = convertFileSrc(event.payload);
    });
    return () => {
      fireAndForget(unlisten.then((off) => off()));
    };
  }, []);

  // Rendu : image + formes validées + forme en cours (+ overlay de recadrage).
  useEffect(() => {
    const canvas = canvasRef.current;
    const ctx = canvas?.getContext("2d");
    if (!canvas || !ctx) return;
    render(ctx, image, draft ? [...shapes, draft] : shapes, canvas.width, canvas.height);
    if (cropMode && cropRect) drawCropOverlay(ctx, cropRect, view.zoom);
  }, [image, shapes, draft, cropMode, cropRect, view.zoom]);

  /** Valide une forme posée (nouvel instantané). */
  const commitShape = useCallback((shape: Shape) => {
    setHistory((h) => pushHistory(h, { ...h.present, shapes: [...h.present.shapes, shape] }));
  }, []);

  const undo = useCallback(() => setHistory((h) => undoHistory(h)), []);
  const redo = useCallback(() => setHistory((h) => redoHistory(h)), []);

  const onPointerDown = useCallback(
    (e: ReactPointerEvent<HTMLDivElement>) => {
      const canvas = canvasRef.current;
      if (!image || !canvas) return;
      // 1) Recadrage (prioritaire) : on saisit une poignée ou l'intérieur.
      if (cropMode && cropRect) {
        const p = toNativePoint(canvas, e.clientX, e.clientY);
        const handle = cropHit(cropRect, p, 8 / view.zoom);
        if (!handle) return;
        cropDrag.current = { handle, start: cropRect, x: p.x, y: p.y };
        e.currentTarget.setPointerCapture(e.pointerId);
        return;
      }
      // 2) Déplacement : outil « main » ou barre Espace maintenue.
      if (tool === "hand" || spaceDown) {
        panStart.current = { x: e.clientX, y: e.clientY, panX: view.panX, panY: view.panY };
        e.currentTarget.setPointerCapture(e.pointerId);
        return;
      }
      // 3) Stylo : on démarre une polyligne.
      if (tool === "pen") {
        penDrawing.current = true;
        setDraft(makePolyline(color, width, [toNativePoint(canvas, e.clientX, e.clientY)]));
        e.currentTarget.setPointerCapture(e.pointerId);
        return;
      }
      // 4) Outils à deux points (flèche / rectangle / ellipse).
      const p = toNativePoint(canvas, e.clientX, e.clientY);
      dragStart.current = p;
      setDraft(makeShape(tool as TwoPointTool, color, width, p, p));
      e.currentTarget.setPointerCapture(e.pointerId);
    },
    [image, cropMode, cropRect, view.zoom, view.panX, view.panY, tool, spaceDown, color, width],
  );

  const onPointerMove = useCallback(
    (e: ReactPointerEvent<HTMLDivElement>) => {
      const canvas = canvasRef.current;
      const vp = viewportRef.current;
      if (!canvas || !vp) return;

      // Recadrage en cours.
      if (cropDrag.current) {
        const p = toNativePoint(canvas, e.clientX, e.clientY);
        const d = cropDrag.current;
        setCropRect(moveCropRect(d.start, d.handle, p.x - d.x, p.y - d.y, imgW, imgH));
        return;
      }
      // Déplacement en cours.
      if (panStart.current) {
        const s = panStart.current;
        setView((v) =>
          clampPan(
            { zoom: v.zoom, panX: s.panX + (e.clientX - s.x), panY: s.panY + (e.clientY - s.y) },
            vp.clientWidth,
            vp.clientHeight,
            imgW,
            imgH,
          ),
        );
        return;
      }
      // Stylo en cours : on ajoute des points (seuil dépendant du zoom).
      if (penDrawing.current && draft?.type === "polyline") {
        const p = toNativePoint(canvas, e.clientX, e.clientY);
        const last = draft.points[draft.points.length - 1];
        if (Math.hypot(p.x - last.x, p.y - last.y) >= 1.5 / view.zoom) {
          setDraft({ ...draft, points: [...draft.points, p] });
        }
        return;
      }
      // Outils à deux points en cours.
      if (dragStart.current) {
        const p = toNativePoint(canvas, e.clientX, e.clientY);
        setDraft(makeShape(tool as TwoPointTool, color, width, dragStart.current, p));
      }
    },
    [draft, tool, color, width, view.zoom, imgW, imgH],
  );

  const onPointerUp = useCallback(
    (e: ReactPointerEvent<HTMLDivElement>) => {
      const canvas = canvasRef.current;
      if (!canvas) return;
      if (cropDrag.current) {
        cropDrag.current = null;
        return;
      }
      if (panStart.current) {
        panStart.current = null;
        return;
      }
      if (penDrawing.current) {
        penDrawing.current = false;
        const shape = draft;
        setDraft(null);
        if (shape?.type === "polyline" && !isDegenerate(shape)) commitShape(shape);
        return;
      }
      if (dragStart.current) {
        const p = toNativePoint(canvas, e.clientX, e.clientY);
        const shape = makeShape(tool as TwoPointTool, color, width, dragStart.current, p);
        dragStart.current = null;
        setDraft(null);
        if (!isDegenerate(shape)) commitShape(shape);
      }
    },
    [draft, tool, color, width, commitShape],
  );

  /** Annule toute interaction de pointeur en cours (perte de capture, OS…). */
  const resetDrag = useCallback(() => {
    dragStart.current = null;
    penDrawing.current = false;
    panStart.current = null;
    cropDrag.current = null;
    setDraft(null);
  }, []);

  // Zoom molette ancré sous le curseur (écouteur natif NON passif pour pouvoir
  // appeler `preventDefault` et empêcher le scroll de la page).
  useEffect(() => {
    const el = viewportRef.current;
    if (!el) return;
    const onWheel = (e: WheelEvent) => {
      if (!image || cropMode) return;
      e.preventDefault();
      const cursor = toCenterPoint(el, e.clientX, e.clientY);
      const factor = e.deltaY < 0 ? ZOOM_STEP : 1 / ZOOM_STEP;
      setView((v) =>
        zoomAroundCursor(v, v.zoom * factor, cursor, el.clientWidth, el.clientHeight, imgW, imgH),
      );
    };
    el.addEventListener("wheel", onWheel, { passive: false });
    return () => el.removeEventListener("wheel", onWheel);
  }, [image, cropMode, imgW, imgH]);

  const zoomAtCenter = useCallback(
    (factor: number) => {
      const el = viewportRef.current;
      if (!el || !image) return;
      setView((v) =>
        zoomAroundCursor(
          v,
          v.zoom * factor,
          { x: 0, y: 0 },
          el.clientWidth,
          el.clientHeight,
          imgW,
          imgH,
        ),
      );
    },
    [image, imgW, imgH],
  );

  const viewFit = useCallback(() => {
    const el = viewportRef.current;
    if (!el || !image) return;
    setView(fitView(el.clientWidth, el.clientHeight, imgW, imgH));
  }, [image, imgW, imgH]);

  const viewActualSize = useCallback(() => {
    const el = viewportRef.current;
    if (!el || !image) return;
    setView(clampPan({ zoom: 1, panX: 0, panY: 0 }, el.clientWidth, el.clientHeight, imgW, imgH));
  }, [image, imgW, imgH]);

  const enterCrop = useCallback(() => {
    const el = viewportRef.current;
    if (!image || !el) return;
    // Entrer en recadrage remet la vue à « Ajuster » et suspend le dessin.
    setView(fitView(el.clientWidth, el.clientHeight, imgW, imgH));
    setCropRect(defaultCropRect(imgW, imgH));
    setDraft(null);
    setCropMode(true);
  }, [image, imgW, imgH]);

  const cancelCrop = useCallback(() => {
    setCropMode(false);
    setCropRect(null);
  }, []);

  const applyCrop = useCallback(async () => {
    if (!image || !cropRect || cropApplying.current) return;
    cropApplying.current = true;
    try {
      const r = clampCropRect(cropRect, imgW, imgH, MIN_CROP);
      const { source, width: nw, height: nh } = await cropImage(image, r);
      const canvas = canvasRef.current;
      if (canvas) {
        canvas.width = nw;
        canvas.height = nh;
      }
      // Le recadrage est un instantané comme un autre → annulable. Les formes
      // sont relues depuis l'état courant (mise à jour fonctionnelle) pour ne
      // pas écraser une édition concurrente survenue pendant l'`await`.
      setHistory((h) =>
        pushHistory(h, {
          image: source,
          width: nw,
          height: nh,
          shapes: cropShapes(h.present.shapes, r),
        }),
      );
      setCropMode(false);
      setCropRect(null);
      setDraft(null);
      const el = viewportRef.current;
      if (el) setView(fitView(el.clientWidth, el.clientHeight, nw, nh));
    } finally {
      cropApplying.current = false;
    }
  }, [image, cropRect, imgW, imgH]);

  // Raccourcis clavier : annuler/rétablir, zoom, recadrage, fermeture.
  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      const key = e.key.toLowerCase();
      if (e.code === "Space") {
        const t = e.target;
        const editable =
          t instanceof HTMLElement &&
          (t.isContentEditable || t.tagName === "INPUT" || t.tagName === "TEXTAREA");
        if (!editable) {
          // Empêche l'activation du bouton focalisé ET le scroll de la page.
          e.preventDefault();
          setSpaceDown(true);
        }
        return;
      }
      if (e.ctrlKey && key === "z" && !e.shiftKey) {
        e.preventDefault();
        undo();
      } else if (e.ctrlKey && (key === "y" || (key === "z" && e.shiftKey))) {
        e.preventDefault();
        redo();
      } else if (e.ctrlKey && key === "0") {
        e.preventDefault();
        viewFit();
      } else if (e.ctrlKey && key === "1") {
        e.preventDefault();
        viewActualSize();
      } else if (e.key === "Enter" && cropMode) {
        e.preventDefault();
        fireAndForget(applyCrop());
      } else if (e.key === "Escape") {
        if (cropMode) cancelCrop();
        else fireAndForget(hideEditor());
      }
    };
    const onKeyUp = (e: KeyboardEvent) => {
      if (e.code === "Space") setSpaceDown(false);
    };
    // Réarme l'état « Espace » si l'événement de relâchement est manqué
    // (perte de focus de la fenêtre, changement d'onglet).
    const onBlur = () => setSpaceDown(false);
    window.addEventListener("keydown", onKeyDown);
    window.addEventListener("keyup", onKeyUp);
    window.addEventListener("blur", onBlur);
    document.addEventListener("visibilitychange", onBlur);
    return () => {
      window.removeEventListener("keydown", onKeyDown);
      window.removeEventListener("keyup", onKeyUp);
      window.removeEventListener("blur", onBlur);
      document.removeEventListener("visibilitychange", onBlur);
    };
  }, [undo, redo, viewFit, viewActualSize, cropMode, cancelCrop, applyCrop]);

  const toPngBytes = useCallback(async (): Promise<Uint8Array> => {
    const src = canvasRef.current;
    if (!src) throw new Error("Canvas indisponible.");
    // On exporte depuis un canvas temporaire (image + formes uniquement) quand
    // l'overlay de recadrage est affiché, afin de ne jamais l'inclure dans la
    // copie/enregistrement.
    let target: HTMLCanvasElement = src;
    if (cropMode) {
      const tmp = document.createElement("canvas");
      tmp.width = imgW;
      tmp.height = imgH;
      const ctx = tmp.getContext("2d");
      if (ctx) {
        render(ctx, image, shapes, imgW, imgH);
        target = tmp;
      }
    }
    const blob = await new Promise<Blob>((resolve) =>
      target.toBlob((b) => resolve(b as Blob), "image/png"),
    );
    return new Uint8Array(await blob.arrayBuffer());
  }, [cropMode, image, shapes, imgW, imgH]);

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

  const cursor = tool === "hand" || spaceDown ? "grab" : "crosshair";
  const zoomPct = Math.round(view.zoom * 100);

  return (
    <div className="flex h-screen flex-col bg-canvas text-ink">
      {/* Barre d'outils : dessin / action */}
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

        {cropMode ? (
          <>
            <button
              type="button"
              onClick={() => fireAndForget(applyCrop())}
              title="Appliquer le recadrage (Entrée)"
              className="rounded-[10px] bg-accent px-3 py-1.5 text-[12px] font-semibold text-canvas transition hover:brightness-110"
            >
              Appliquer
            </button>
            <button
              type="button"
              onClick={cancelCrop}
              title="Annuler le recadrage (Échap)"
              className="rounded-[10px] border border-line bg-white/5 px-3 py-1.5 text-[12px] font-semibold text-ink transition hover:bg-white/10"
            >
              Annuler
            </button>
          </>
        ) : (
          <button
            type="button"
            onClick={enterCrop}
            disabled={!image}
            title="Recadrer"
            aria-label="Recadrer"
            className="flex h-8 items-center gap-1.5 rounded-lg border border-line bg-white/5 px-2.5 text-[12px] font-semibold text-muted transition hover:bg-white/10 disabled:opacity-40"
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
              <path d="M6 2v14a2 2 0 0 0 2 2h14M18 22V8a2 2 0 0 0-2-2H2" />
            </svg>
            Recadrer
          </button>
        )}

        <span className="mx-1 h-6 w-px bg-line" />

        <button
          type="button"
          onClick={undo}
          disabled={!canUndo}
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
          disabled={!canRedo}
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

      {/* Zone de travail : le canvas est dimensionné en CSS (zoom) mais son
          bitmap reste en résolution native. */}
      <div
        ref={viewportRef}
        onPointerDown={onPointerDown}
        onPointerMove={onPointerMove}
        onPointerUp={onPointerUp}
        onPointerCancel={resetDrag}
        onLostPointerCapture={resetDrag}
        className="relative flex flex-1 items-center justify-center overflow-hidden bg-canvas [background-image:repeating-conic-gradient(#0f1218_0%_25%,#131722_0%_50%)] [background-size:22px_22px]"
        style={{ cursor, touchAction: "none" }}
      >
        <canvas
          ref={canvasRef}
          className={`block rounded-md border border-line shadow-2xl ${image ? "" : "hidden"}`}
          style={{
            width: imgW * view.zoom,
            height: imgH * view.zoom,
            transform: `translate(${view.panX}px, ${view.panY}px)`,
          }}
        />
        {!image && <span className="text-muted">Chargement…</span>}
      </div>

      {/* Pied de page : dimensions + zoom + actions */}
      <div className="flex items-center justify-between border-t border-line bg-surface px-3 py-2 text-[11px] text-muted">
        <div className="flex items-center gap-2">
          <span>{imgW > 0 ? `${imgW} × ${imgH}` : "Aucune image"}</span>
          <span className="mx-1 h-4 w-px bg-line" />
          <button
            type="button"
            onClick={() => zoomAtCenter(1 / ZOOM_STEP)}
            disabled={!image || view.zoom <= MIN_ZOOM}
            title="Zoom arrière"
            aria-label="Zoom arrière"
            className="flex h-6 w-6 items-center justify-center rounded-md border border-line bg-white/5 transition hover:bg-white/10 disabled:opacity-40"
          >
            −
          </button>
          <button
            type="button"
            onClick={viewActualSize}
            disabled={!image}
            title="Taille réelle (Ctrl+1)"
            className="min-w-[52px] rounded-md border border-line bg-white/5 px-2 py-1 tabular-nums transition hover:bg-white/10 disabled:opacity-40"
          >
            {zoomPct} %
          </button>
          <button
            type="button"
            onClick={() => zoomAtCenter(ZOOM_STEP)}
            disabled={!image || view.zoom >= MAX_ZOOM}
            title="Zoom avant"
            aria-label="Zoom avant"
            className="flex h-6 w-6 items-center justify-center rounded-md border border-line bg-white/5 transition hover:bg-white/10 disabled:opacity-40"
          >
            +
          </button>
          <button
            type="button"
            onClick={viewFit}
            disabled={!image}
            title="Ajuster (Ctrl+0)"
            className="rounded-md border border-line bg-white/5 px-2 py-1 font-semibold transition hover:bg-white/10 disabled:opacity-40"
          >
            Ajuster
          </button>
        </div>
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
