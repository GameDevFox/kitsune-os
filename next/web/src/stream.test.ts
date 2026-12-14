// However a stream's bytes are divided up, the same frames come out.
import { expect, test } from "vitest";
import { readFrames } from "./stream";

const encode = (text: string): Uint8Array => new TextEncoder().encode(text);
const part = (text: string): Uint8Array => encode(`--frame\r\nContent-Type: image/jpeg\r\nContent-Length: ${text.length}\r\n\r\n${text}\r\n`);
const TEXTS = ["one", "frame two, \r\n\r\n with a gap", ""];
const ALL = new Uint8Array(TEXTS.map(part).flatMap((bytes) => Array.from(bytes)));

const readerOf = (chunks: Uint8Array[]): ReadableStreamDefaultReader<Uint8Array> => {
  const queue = [...chunks];
  const read = async () => (queue.length ? { done: false as const, value: queue.shift()! } : { done: true as const, value: undefined });
  return { read } as unknown as ReadableStreamDefaultReader<Uint8Array>;
};

const framesFrom = async (chunks: Uint8Array[]): Promise<string[]> => {
  const frames: Blob[] = [];
  await readFrames(readerOf(chunks), (frame) => frames.push(frame));
  return Promise.all(frames.map((frame) => frame.text()));
};

test("frames in one read all come out", async () => {
  expect(await framesFrom([ALL])).toEqual(TEXTS);
});

test("frames in one-byte reads all come out", async () => {
  expect(await framesFrom(Array.from(ALL, (byte) => new Uint8Array([byte])))).toEqual(TEXTS);
});

test("a frame bigger than the buffer still comes out", async () => {
  const size = 3 * 1024 * 1024;
  const sizes: number[] = [];
  await readFrames(readerOf([encode(`--frame\r\nContent-Length: ${size}\r\n\r\n`), new Uint8Array(size).fill(7)]), (frame) => sizes.push(frame.size));
  expect(sizes).toEqual([size]);
});

test("a frame with no length is an error", async () => {
  await expect(framesFrom([encode("--frame\r\nContent-Type: image/jpeg\r\n\r\nabc")])).rejects.toThrow("without a length");
});
