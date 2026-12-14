// The Pi's screen on a canvas: zoom, pan, a pixel grid when zoomed in, and, while
// examining, a marker and readout for the pixel under the pointer.
//
// It's in one of three modes. Fit shows the whole picture as large as it goes, beside the
// control panel while that's open, so the panel never covers it, and Fill
// covers the whole canvas, cropping what doesn't fit. Both are locked: they're kept
// whatever happens to the canvas's size, and nothing zooms or pans. Free zooms and pans
// as asked, to any size. Kept out of React, as it redraws far more
// often than anything else changes.

export const WIDTH = 1920;
export const HEIGHT = 1080;
const MIN_ZOOM = 0.1;
const MAX_ZOOM = 64;
export const ZOOM_STEP = 2;
export const WHEEL_STEP = 1.25;
/** A grid only helps once pixels are big enough to tell apart. */
const GRID_FROM_ZOOM = 8;
const GRID_COLOR = "#ffffff30";
const MARKER_COLOR = "#0ff";
/**
 * Diagonal stripes behind the picture, so the page's own background can't be taken for
 * the Pi's screen, which is often black at its edges.
 */
const BACKDROP = "#151515";
const BACKDROP_STRIPE = "#232323";
const BACKDROP_PERIOD = 12;
const BACKDROP_STRIPE_WIDTH = 4;
const MARKER_WIDTH = 2;

/** Where the image's top-left corner is on the canvas, and canvas pixels per image pixel. */
export type View = { zoom: number; left: number; top: number };
export type Mode = "fit" | "fill" | "free";
export type Point = { x: number; y: number };
export type Pixel = Point & { hex: string; rgb: [number, number, number] };

export type Viewer = {
  view: () => View;
  /** Shows a particular view, which only Free mode keeps, so it switches to that. */
  setView: (view: View) => void;
  mode: () => Mode;
  setMode: (mode: Mode) => void;
  /** Matches the canvas to the window, keeping a locked mode locked. */
  resize: () => void;
  /** How much of the canvas's left the control panel covers, in CSS pixels, which Fit leaves clear. */
  setCovered: (width: number) => void;
  /** Zooms, keeping the image pixel under a canvas position in place. Only in Free mode. */
  zoomAt: (factor: number, x: number, y: number) => void;
  zoomCenter: (factor: number) => void;
  /** Moves the image. Only in Free mode. */
  panBy: (dx: number, dy: number) => void;
  /** Marks the image pixel under a canvas position, or none if it's off the image. */
  hoverAt: (x: number, y: number) => void;
  setHover: (pixel: Point | null) => void;
  show: (image: ImageBitmap) => void;
  /** Whether to mark the pixel under the pointer and read its color, which is off at first. */
  setExamining: (on: boolean) => void;
  draw: () => void;
  /** Canvas pixels per CSS pixel. */
  cssToCanvas: (value: number) => number;
};

const clampZoom = (value: number): number => Math.min(MAX_ZOOM, Math.max(MIN_ZOOM, value));

export const createViewer = (
  canvas: HTMLCanvasElement,
  onZoom: (zoom: number) => void,
  onPixel: (pixel: Pixel | null) => void,
  onMode: (mode: Mode) => void,
): Viewer => {
  const context = canvas.getContext("2d", { alpha: false })!;
  // One pixel, for reading the color under the pointer, so that frames need no second copy.
  const probe = document.createElement("canvas");
  probe.width = 1;
  probe.height = 1;
  const probeContext = probe.getContext("2d", { willReadFrequently: true })!;
  const tile = document.createElement("canvas");
  tile.width = BACKDROP_PERIOD;
  tile.height = BACKDROP_PERIOD;
  const tileContext = tile.getContext("2d")!;
  tileContext.fillStyle = BACKDROP;
  tileContext.fillRect(0, 0, BACKDROP_PERIOD, BACKDROP_PERIOD);
  tileContext.strokeStyle = BACKDROP_STRIPE;
  tileContext.lineWidth = BACKDROP_STRIPE_WIDTH;
  tileContext.beginPath();
  // The stripe, and its ends from the neighbouring tiles, so the pattern runs on unbroken.
  for (const offset of [-BACKDROP_PERIOD, 0, BACKDROP_PERIOD]) {
    tileContext.moveTo(offset, BACKDROP_PERIOD);
    tileContext.lineTo(offset + BACKDROP_PERIOD, 0);
  }
  tileContext.stroke();
  const backdrop = context.createPattern(tile, "repeat")!;
  let zoom = 1;
  let left = 0;
  let top = 0;
  let hover: Point | null = null;
  let current: ImageBitmap | null = null;
  let examining = false;
  let mode: Mode = "fit";
  let covered = 0;
  let drawQueued = false;

  const showPixel = (): void => {
    if (!examining || !hover || !current) {
      return;
    }
    probeContext.drawImage(current, -hover.x, -hover.y);
    const [r, g, b] = probeContext.getImageData(0, 0, 1, 1).data;
    const hex = [r, g, b].map((value) => value.toString(16).padStart(2, "0")).join("");
    onPixel({ x: hover.x, y: hover.y, hex, rgb: [r, g, b] });
  };

  const drawGrid = (): void => {
    context.strokeStyle = GRID_COLOR;
    context.lineWidth = 1;
    context.beginPath();
    const firstX = Math.max(0, Math.floor(-left / zoom));
    const lastX = Math.min(WIDTH, Math.ceil((canvas.width - left) / zoom));
    const firstY = Math.max(0, Math.floor(-top / zoom));
    const lastY = Math.min(HEIGHT, Math.ceil((canvas.height - top) / zoom));
    for (let x = firstX; x <= lastX; x++) {
      const at = Math.round(left + x * zoom) + 0.5;
      context.moveTo(at, top + firstY * zoom);
      context.lineTo(at, top + lastY * zoom);
    }
    for (let y = firstY; y <= lastY; y++) {
      const at = Math.round(top + y * zoom) + 0.5;
      context.moveTo(left + firstX * zoom, at);
      context.lineTo(left + lastX * zoom, at);
    }
    context.stroke();
  };

  const draw = (): void => {
    context.setTransform(1, 0, 0, 1, 0, 0);
    context.fillStyle = backdrop;
    context.fillRect(0, 0, canvas.width, canvas.height);
    context.imageSmoothingEnabled = false;
    if (current) {
      context.drawImage(current, left, top, WIDTH * zoom, HEIGHT * zoom);
    }
    if (zoom >= GRID_FROM_ZOOM) {
      drawGrid();
    }
    // While the mouse is captured the pointer doesn't move here, so the marker would sit
    // frozen over the picture.
    if (examining && hover && !document.pointerLockElement) {
      context.strokeStyle = MARKER_COLOR;
      context.lineWidth = MARKER_WIDTH;
      context.strokeRect(left + hover.x * zoom, top + hover.y * zoom, zoom, zoom);
    }
    onZoom(zoom);
    showPixel();
  };

  const cssToCanvas = (value: number): number => value * (canvas.width / window.innerWidth);

  /** In a locked mode, works out the view from the canvas's size, and in Fit, from what the panel leaves. */
  const lock = (): void => {
    if (mode === "free") return;
    const scale = mode === "fit" ? Math.min : Math.max;
    const from = mode === "fit" ? Math.min(cssToCanvas(covered), canvas.width) : 0;
    const width = canvas.width - from;
    zoom = scale(width / WIDTH, canvas.height / HEIGHT);
    left = from + (width - WIDTH * zoom) / 2;
    top = (canvas.height - HEIGHT * zoom) / 2;
  };

  const setMode = (next: Mode): void => {
    mode = next;
    onMode(mode);
    lock();
    draw();
  };

  const zoomAt = (factor: number, x: number, y: number): void => {
    if (mode !== "free") return;
    const next = clampZoom(zoom * factor);
    left = x - ((x - left) * next) / zoom;
    top = y - ((y - top) * next) / zoom;
    zoom = next;
    draw();
  };

  return {
    view: () => ({ zoom, left, top }),
    setView: (view) => {
      mode = "free";
      onMode(mode);
      zoom = clampZoom(view.zoom);
      left = view.left;
      top = view.top;
      draw();
    },
    resize: () => {
      const scale = window.devicePixelRatio || 1;
      canvas.width = Math.round(window.innerWidth * scale);
      canvas.height = Math.round(window.innerHeight * scale);
      lock();
      draw();
    },
    setCovered: (width) => {
      covered = width;
      lock();
      draw();
    },
    mode: () => mode,
    setMode,
    zoomAt,
    zoomCenter: (factor) => zoomAt(factor, canvas.width / 2, canvas.height / 2),
    panBy: (dx, dy) => {
      if (mode !== "free") return;
      left += dx;
      top += dy;
    },
    hoverAt: (x, y) => {
      const imageX = Math.floor((x - left) / zoom);
      const imageY = Math.floor((y - top) / zoom);
      const inside = imageX >= 0 && imageX < WIDTH && imageY >= 0 && imageY < HEIGHT;
      hover = inside ? { x: imageX, y: imageY } : null;
      draw();
    },
    setHover: (pixel) => {
      hover = pixel;
    },
    // Frames are drawn only when the browser is about to paint. Firefox keeps every image a
    // canvas draws until the tab next paints, and a tab behind another never does, so
    // drawing each frame as it arrived held about 240 MB/s of decoded frames there until
    // the PC ran out of memory on 2026-11-08. Animation frames don't run in such a tab.
    show: (image) => {
      current?.close();
      current = image;
      if (drawQueued) {
        return;
      }
      drawQueued = true;
      requestAnimationFrame(() => {
        drawQueued = false;
        draw();
      });
    },
    setExamining: (on) => {
      examining = on;
      draw();
    },
    draw,
    cssToCanvas,
  };
};
