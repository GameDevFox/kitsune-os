// However the stream is divided up, the same text comes out, without the header.
import { expect, test } from "vitest";
import { appendSerial, EMPTY, MOST_CHARACTERS, type SerialText } from "./serial";

const STREAM = "kitsune-uart history=12\nboot\nUSB: ok\nlater\n";
const TEXT = "boot\nUSB: ok\nlater\n";

const fed = (chunks: string[]): SerialText => chunks.reduce(appendSerial, EMPTY);

test("the whole stream at once loses only its header", () => {
  expect(fed([STREAM]).text).toBe(TEXT);
});

test("every split of the stream gives the same text", () => {
  for (let at = 0; at <= STREAM.length; at++) {
    expect(fed([STREAM.slice(0, at), STREAM.slice(at)]).text).toBe(TEXT);
  }
});

test("a byte at a time gives the same text", () => {
  expect(fed([...STREAM]).text).toBe(TEXT);
});

test("a stream without the header is shown whole", () => {
  expect(fed(["hello\n", "there"]).text).toBe("hello\nthere");
  expect(fed(["kit", "ten\n"]).text).toBe("kitten\n");
  // Nothing that could still become the header is held back.
  expect(fed(["hello"]).text).toBe("hello");
});

test("carriage returns, escapes and packet bytes are dropped, newlines and tabs kept", () => {
  expect(fed(["kitsune-uart history=0\n", "a\r\n\tb\u001b\u0000\u0002c�\n"]).text).toBe("a\n\tbc\n");
});

test("only the newest text is kept", () => {
  const long = "x".repeat(MOST_CHARACTERS);
  const state = fed(["kitsune-uart history=0\n", long, "end"]);
  expect(state.text.length).toBe(MOST_CHARACTERS);
  expect(state.text.endsWith("end")).toBe(true);
});
