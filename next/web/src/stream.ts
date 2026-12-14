// Reading `/video`, a multipart stream of JPEG frames, each part with a Content-Length.

/** Room for a typical frame, which grows if one's bigger. */
const INITIAL_BUFFER_BYTES = 1024 * 1024;
const HEADER_END = [13, 10, 13, 10];
const textDecoder = new TextDecoder();

const findHeaderEnd = (bytes: Uint8Array, length: number): number => {
  for (let at = 0; at + HEADER_END.length <= length; at++) {
    if (HEADER_END.every((byte, offset) => bytes[at + offset] === byte)) {
      return at;
    }
  }
  return -1;
};

/** Hands each frame of a multipart stream to `onFrame`, however its bytes were divided up. */
export const readFrames = async (reader: ReadableStreamDefaultReader<Uint8Array>, onFrame: (frame: Blob) => void): Promise<void> => {
  let buffer = new Uint8Array(INITIAL_BUFFER_BYTES);
  let used = 0;
  // Where the current frame's bytes start, and how many there are, once its header is in.
  let frameAt = 0;
  let frameBytes = -1;
  for (;;) {
    const { done, value } = await reader.read();
    if (done) {
      return;
    }
    if (used + value.length > buffer.length) {
      const bigger = new Uint8Array(Math.max(buffer.length * 2, used + value.length));
      bigger.set(buffer.subarray(0, used));
      buffer = bigger;
    }
    buffer.set(value, used);
    used += value.length;
    for (;;) {
      if (frameBytes < 0) {
        const headerEnd = findHeaderEnd(buffer, used);
        if (headerEnd < 0) {
          break;
        }
        const length = /content-length: *(\d+)/i.exec(textDecoder.decode(buffer.subarray(0, headerEnd)));
        if (!length) {
          throw new Error("a frame without a length");
        }
        frameAt = headerEnd + HEADER_END.length;
        frameBytes = Number(length[1]);
      }
      const frameEnd = frameAt + frameBytes;
      if (used < frameEnd) {
        break;
      }
      onFrame(new Blob([buffer.slice(frameAt, frameEnd)], { type: "image/jpeg" }));
      buffer.copyWithin(0, frameEnd, used);
      used -= frameEnd;
      frameBytes = -1;
    }
  }
};
