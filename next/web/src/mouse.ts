// While the mouse is captured, its movement goes to the Pi's cursor.

/** How often added-up movement goes to the Pi, at most. About 60 times a second. */
const SEND_MS = 16;
/** The movement fits a signed 16-bit number each way. */
const MAX_DELTA = 32767;

const clamp = (value: number): number => Math.max(-MAX_DELTA, Math.min(MAX_DELTA, Math.round(value)));

/** Starts adding up captured movement and sending it, one request at a time, so a slow connection just sends bigger moves. */
export const startMouse = (): void => {
  let x = 0;
  let y = 0;
  document.addEventListener("mousemove", (event) => {
    if (document.pointerLockElement) {
      x += event.movementX;
      y += event.movementY;
    }
  });
  const send = async (): Promise<void> => {
    for (;;) {
      if (x !== 0 || y !== 0) {
        const dx = clamp(x);
        const dy = clamp(y);
        x -= dx;
        y -= dy;
        try {
          await fetch("/mouse", { method: "POST", body: new Int16Array([dx, dy]).buffer });
        } catch {
          // A lost move doesn't matter, as the next one carries on from wherever it landed.
        }
      }
      await new Promise((resolve) => setTimeout(resolve, SEND_MS));
    }
  };
  send();
};
