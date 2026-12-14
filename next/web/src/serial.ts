// Reading `/serial`, the Pi's serial output as the server's viewers get it: a header line
// saying how much history follows, the history, then each new byte as it arrives.

/** The server's first line, before the history. */
const HEADER_PREFIX = "kitsune-uart history=";
/** How much text is kept: the server's 64 KB of history, and a good while after it. */
export const MOST_CHARACTERS = 256 * 1024;
/** How long to wait before reading again after the stream ends, as on a server restart. */
const RECONNECT_MS = 1000;

export type SerialText = {
  text: string;
  /** Text held back until the header line is complete. */
  pending: string;
  headerDone: boolean;
};

export const EMPTY: SerialText = { text: "", pending: "", headerDone: false };

/**
 * Control characters, other than a newline or tab, which would show as boxes: carriage
 * returns, escapes, and the bytes of the kernel's binary packets.
 */
const UNPRINTABLE = /[\u0000-\u0008\u000b-\u001f\u007f�]/g;

const keep = (text: string): string => (text.length > MOST_CHARACTERS ? text.slice(text.length - MOST_CHARACTERS) : text);

/** Adds a chunk of the stream, however it was divided up. */
export const appendSerial = (state: SerialText, chunk: string): SerialText => {
  if (state.headerDone) {
    return { ...state, text: keep(state.text + chunk.replace(UNPRINTABLE, "")) };
  }
  const waiting = state.pending + chunk;
  const lineEnd = waiting.indexOf("\n");
  if (lineEnd < 0) {
    // Not the server's header after all: show it as it is.
    if (!HEADER_PREFIX.startsWith(waiting) && !waiting.startsWith(HEADER_PREFIX)) {
      return appendSerial({ ...state, pending: "", headerDone: true }, waiting);
    }
    return { ...state, pending: waiting };
  }
  const rest = waiting.startsWith(HEADER_PREFIX) ? waiting.slice(lineEnd + 1) : waiting;
  return appendSerial({ ...state, pending: "", headerDone: true }, rest);
};

/**
 * Reads `/serial` until stopped, reading again from the start whenever it ends, and hands
 * the whole text so far to `onText` as it grows. Returns the stop.
 */
export const startSerial = (onText: (text: string) => void): (() => void) => {
  const abort = new AbortController();
  let retry: ReturnType<typeof setTimeout> | undefined;
  const read = async (): Promise<void> => {
    // A new connection gets the history again, so it starts from nothing.
    let state = EMPTY;
    const decoder = new TextDecoder();
    try {
      const response = await fetch("/serial", { signal: abort.signal, cache: "no-store" });
      const reader = response.body!.getReader();
      for (;;) {
        const { done, value } = await reader.read();
        if (done) break;
        state = appendSerial(state, decoder.decode(value, { stream: true }));
        onText(state.text);
      }
    } catch {
      // Stopped, or the server went away: either way, what follows decides.
    }
    if (!abort.signal.aborted) retry = setTimeout(read, RECONNECT_MS);
  };
  read();
  return () => {
    abort.abort();
    clearTimeout(retry);
  };
};
