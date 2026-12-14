// What the mouse does on the screen's canvas: the wheel zooms, a drag pans, hovering marks a
// pixel, and a click, rather than a drag, calls `onClick`, which usually captures the mouse
// for the Pi.

import { WHEEL_STEP, type Viewer } from "./viewer";

/** How far a press can move, in CSS pixels, and still be a click rather than a pan. */
const CLICK_MAX_MOVE = 4;

/** Wires up the canvas, and returns how to undo it. */
export const attachScreen = (canvas: HTMLCanvasElement, viewer: Viewer, onClick: () => void): (() => void) => {
  let dragging: { x: number; y: number } | null = null;
  let pressedAt: { x: number; y: number } | null = null;
  const at = (event: MouseEvent) => ({ x: viewer.cssToCanvas(event.offsetX), y: viewer.cssToCanvas(event.offsetY) });

  const wheel = (event: WheelEvent): void => {
    event.preventDefault();
    const { x, y } = at(event);
    viewer.zoomAt(event.deltaY < 0 ? WHEEL_STEP : 1 / WHEEL_STEP, x, y);
  };
  const down = (event: PointerEvent): void => {
    canvas.setPointerCapture(event.pointerId);
    dragging = at(event);
    pressedAt = { x: event.clientX, y: event.clientY };
  };
  const up = (event: PointerEvent): void => {
    dragging = null;
    const moved = pressedAt && Math.hypot(event.clientX - pressedAt.x, event.clientY - pressedAt.y);
    if (moved !== null && moved <= CLICK_MAX_MOVE && !document.pointerLockElement) {
      onClick();
    }
    pressedAt = null;
  };
  const move = (event: PointerEvent): void => {
    const point = at(event);
    if (dragging) {
      viewer.panBy(point.x - dragging.x, point.y - dragging.y);
      dragging = point;
    }
    viewer.hoverAt(point.x, point.y);
  };

  canvas.addEventListener("wheel", wheel, { passive: false });
  canvas.addEventListener("pointerdown", down);
  canvas.addEventListener("pointerup", up);
  canvas.addEventListener("pointermove", move);
  // Hides or brings back the pixel marker at once, even while paused.
  document.addEventListener("pointerlockchange", viewer.draw);
  return () => {
    canvas.removeEventListener("wheel", wheel);
    canvas.removeEventListener("pointerdown", down);
    canvas.removeEventListener("pointerup", up);
    canvas.removeEventListener("pointermove", move);
    document.removeEventListener("pointerlockchange", viewer.draw);
  };
};
