// The sound player's decoding and timing, which need no browser.
import { describe, expect, test } from "vitest";
import { FRAME_BYTES, FrameReader, LEAD_SECONDS, MAX_AHEAD_SECONDS, Schedule, toChannels } from "./sound";

const FULL_SCALE = 32768;
/** Interleaved left and right 16-bit little-endian samples, as the server sends them. */
const pcm = (pairs: [number, number][]): Uint8Array => {
  const view = new DataView(new ArrayBuffer(pairs.length * FRAME_BYTES));
  pairs.forEach(([left, right], frame) => {
    view.setInt16(frame * FRAME_BYTES, left, true);
    view.setInt16(frame * FRAME_BYTES + FRAME_BYTES / 2, right, true);
  });
  return new Uint8Array(view.buffer);
};
const PAIRS: [number, number][] = [[0, 1000], [-32768, 32767], [16384, -16384]];

describe("samples", () => {
  test("become left and right, scaled to -1 to 1", () => {
    const [left, right] = toChannels(pcm(PAIRS));
    expect(Array.from(left)).toEqual(PAIRS.map(([value]) => value / FULL_SCALE));
    expect(Array.from(right)).toEqual(PAIRS.map(([, value]) => value / FULL_SCALE));
  });

  test("split anywhere still give every frame once, in order", () => {
    const bytes = pcm(PAIRS);
    for (let split = 0; split <= bytes.length; split++) {
      const reader = FrameReader();
      const parts = [reader.push(bytes.subarray(0, split)), reader.push(bytes.subarray(split))];
      expect(parts.flatMap(([channel]) => Array.from(channel)), `split at ${split}`).toEqual(PAIRS.map(([value]) => value / FULL_SCALE));
      expect(parts.flatMap(([, channel]) => Array.from(channel)), `split at ${split}`).toEqual(PAIRS.map(([, value]) => value / FULL_SCALE));
    }
  });
});

const PIECE = 0.02;

describe("the schedule", () => {
  test("plays pieces arriving steadily back to back", () => {
    const schedule = Schedule();
    const first = schedule.place(10, PIECE)!;
    expect(first).toBe(10 + LEAD_SECONDS);
    expect(schedule.place(10 + PIECE, PIECE)).toBe(first + PIECE);
    expect(schedule.place(10 + 2 * PIECE, PIECE)).toBe(first + PIECE + PIECE);
  });

  test("starts a little ahead of now again after a gap", () => {
    const schedule = Schedule();
    schedule.place(10, PIECE);
    expect(schedule.place(20, PIECE)).toBe(20 + LEAD_SECONDS);
  });

  test("drops pieces that bunch up until the queue shrinks", () => {
    const schedule = Schedule();
    const placed = Array.from({ length: 100 }, () => schedule.place(10, PIECE));
    const kept = placed.filter((start): start is number => start !== null);
    expect(placed).toContain(null);
    expect(Math.max(...kept) - 10).toBeLessThanOrEqual(MAX_AHEAD_SECONDS);
    // Once time has moved on, pieces are taken again.
    expect(schedule.place(10 + MAX_AHEAD_SECONDS, PIECE)).not.toBeNull();
  });
});
