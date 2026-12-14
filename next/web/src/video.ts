// Keeps one stream of frames from `/video` open, except while paused, when nothing needs
// sending, and decodes only the newest frame, so a slow browser skips frames rather than
// falling behind. Reports how it's going once a second.

import { readFrames } from "./stream";

const RETRY_MS = 500;
/** How often the stream's readout updates. */
const RATE_MS = 1000;
const MS_PER_SECOND = 1000;
const BYTES_PER_MB = 1024 * 1024;
/** With nothing new for this long, the stream is reconnected and the picture is called old. */
const STALL_MS = 2000;

export type VideoEvents = {
  isPaused: () => boolean;
  onImage: (image: ImageBitmap) => void;
  /** Why there's no picture, or "" once there is one again. */
  onStatus: (status: string) => void;
  onRate: (rate: string) => void;
};

export type Video = {
  /** Drops the stream at once, as when pausing. */
  abort: () => void;
  /** Takes a frame as if it had just arrived. */
  receiveFrame: (frame: Blob) => void;
};

const sleep = (ms: number): Promise<void> => new Promise((resolve) => setTimeout(resolve, ms));

export const startVideo = (events: VideoEvents): Video => {
  let stream: AbortController | null = null;
  let lastFrameAt = 0;
  let shown = 0;
  let bytes = 0;
  let skipped = 0;
  let drawMs = 0;
  let newest: Blob | null = null;
  let decoding = false;

  const decodeNewest = async (): Promise<void> => {
    if (decoding) {
      return;
    }
    decoding = true;
    while (newest) {
      const blob = newest;
      newest = null;
      // Nothing can be seen, so decoding would only cost CPU.
      if (document.hidden) {
        continue;
      }
      const decodeStart = performance.now();
      try {
        const image = await createImageBitmap(blob);
        if (events.isPaused()) {
          image.close();
        } else {
          events.onStatus("");
          events.onImage(image);
          shown += 1;
          drawMs += performance.now() - decodeStart;
        }
      } catch {
        // One damaged frame isn't worth reporting, as the next is along shortly.
      }
    }
    decoding = false;
  };

  const receiveFrame = (blob: Blob): void => {
    bytes += blob.size;
    lastFrameAt = performance.now();
    if (newest) {
      skipped += 1;
    }
    newest = blob;
    decodeNewest();
  };

  setInterval(() => {
    const perSecond = MS_PER_SECOND / RATE_MS;
    const averageMs = shown ? drawMs / shown : 0;
    const skippedText = skipped ? `, ${skipped * perSecond} skipped` : "";
    events.onRate(`${shown * perSecond} frames/s${skippedText}, ${((bytes * perSecond) / BYTES_PER_MB).toFixed(1)} MB/s, ${averageMs.toFixed(1)} ms to decode and draw`);
    shown = 0;
    bytes = 0;
    skipped = 0;
    drawMs = 0;
    if (!events.isPaused() && stream && performance.now() - lastFrameAt > STALL_MS) {
      events.onStatus("no frame: nothing new from the card");
      stream.abort();
    }
  }, RATE_MS);

  const run = async (): Promise<void> => {
    for (;;) {
      if (events.isPaused()) {
        await sleep(RETRY_MS);
        continue;
      }
      stream = new AbortController();
      lastFrameAt = performance.now();
      try {
        const response = await fetch("/video", { cache: "no-store", signal: stream.signal });
        if (!response.ok) {
          throw new Error(await response.text());
        }
        await readFrames(response.body!.getReader(), receiveFrame);
      } catch (error) {
        if (!events.isPaused() && !(error instanceof DOMException && error.name === "AbortError")) {
          events.onStatus(`no frame: ${error instanceof Error ? error.message : String(error)}`);
        }
      }
      stream = null;
      await sleep(RETRY_MS);
    }
  };
  run();
  return { abort: () => stream?.abort(), receiveFrame };
};
