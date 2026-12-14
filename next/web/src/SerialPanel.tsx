// The serial panel, which the button in the top right slides out: the Pi's raw serial
// output, as `cargo uart` shows it, read from `/serial` while the panel is open. Unlike the
// control panel it floats over the screen rather than narrowing it, and its left edge can
// be dragged to make it wider or narrower.

import { SquareTerminal, X } from "lucide-react";
import { memo, useEffect, useLayoutEffect, useMemo, useRef, useState, type PointerEvent } from "react";

import { Button } from "@/components/ui/button";
import { startSerial } from "./serial";

const DEFAULT_WIDTH_PX = 560;
const NARROWEST_PX = 240;
/** Room always left beside it, so the screen can still be reached. */
const SCREEN_LEFT_PX = 80;
/** Close enough to the bottom to count as following new output. */
const FOLLOW_SLACK_PX = 24;
const WIDTH_KEY = "kitsune.serialWidth";

const clampWidth = (width: number): number => Math.max(NARROWEST_PX, Math.min(width, window.innerWidth - SCREEN_LEFT_PX));

/** The width it last had in this browser, which is only a convenience. */
const savedWidth = (): number => {
  try {
    const saved = Number(localStorage.getItem(WIDTH_KEY));
    return saved > 0 ? saved : DEFAULT_WIDTH_PX;
  } catch {
    return DEFAULT_WIDTH_PX;
  }
};

const saveWidth = (width: number): void => {
  try {
    localStorage.setItem(WIDTH_KEY, String(Math.round(width)));
  } catch {
    // Without storage it starts at the default next time.
  }
};

/** One line of output, which only draws again when its own text changes. */
// An empty line holds a break, or copying the text would leave it out.
const Line = memo(({ text }: { text: string }) => <div className="serial-line">{text || <br />}</div>);

export const SerialPanel = () => {
  const [open, setOpen] = useState(false);
  const [text, setText] = useState("");
  const [width, setWidth] = useState(() => clampWidth(savedWidth()));
  const output = useRef<HTMLDivElement>(null);
  const following = useRef(true);
  const dragging = useRef(false);
  const lines = useMemo(() => text.split("\n"), [text]);

  // Read only while open; opening again starts from the server's history.
  useEffect(() => {
    if (!open) return;
    following.current = true;
    return startSerial(setText);
  }, [open]);

  // New output keeps it at the bottom, unless it's been scrolled up to read.
  useLayoutEffect(() => {
    const element = output.current;
    if (element && following.current) element.scrollTop = element.scrollHeight;
  }, [text]);

  useEffect(() => {
    const onResize = (): void => setWidth((current) => clampWidth(current));
    window.addEventListener("resize", onResize);
    return () => window.removeEventListener("resize", onResize);
  }, []);

  const onScroll = (): void => {
    const element = output.current!;
    following.current = element.scrollHeight - element.scrollTop - element.clientHeight < FOLLOW_SLACK_PX;
  };

  const startDrag = (event: PointerEvent<HTMLDivElement>): void => {
    event.preventDefault();
    event.currentTarget.setPointerCapture(event.pointerId);
    dragging.current = true;
  };
  const drag = (event: PointerEvent<HTMLDivElement>): void => {
    if (dragging.current) setWidth(clampWidth(window.innerWidth - event.clientX));
  };
  // The width from where it was let go, as the last render's may be a move behind.
  const endDrag = (event: PointerEvent<HTMLDivElement>): void => {
    if (!dragging.current) return;
    dragging.current = false;
    const final = clampWidth(window.innerWidth - event.clientX);
    setWidth(final);
    saveWidth(final);
  };

  return (
    <>
      <Button
        id="serial-button"
        variant="ghost"
        size="icon"
        aria-label="Serial output"
        aria-expanded={open}
        className="absolute right-2 top-2 bg-black/50 text-neutral-200"
        onClick={() => setOpen(!open)}
      >
        <SquareTerminal />
      </Button>
      <aside
        id="serial"
        aria-label="Serial output"
        aria-hidden={!open}
        inert={!open}
        style={{ width }}
        className={`absolute inset-y-0 right-0 z-40 flex flex-col border-l border-neutral-700 bg-neutral-950/90 shadow-2xl transition-transform duration-300 ease-out ${open ? "translate-x-0" : "translate-x-full"}`}
      >
        <div
          id="serial-handle"
          role="separator"
          aria-orientation="vertical"
          aria-label="Resize the serial panel"
          className="absolute inset-y-0 -left-1 w-2 cursor-col-resize touch-none hover:bg-orange-400/40 active:bg-orange-400/60"
          onPointerDown={startDrag}
          onPointerMove={drag}
          onPointerUp={endDrag}
          onPointerCancel={endDrag}
        />
        <header className="flex items-center justify-between border-b border-neutral-800 px-3 py-2">
          <h2 className="text-xs font-semibold uppercase tracking-wide text-orange-400">Serial</h2>
          <Button variant="ghost" size="icon" aria-label="Close the serial panel" onClick={() => setOpen(false)}>
            <X />
          </Button>
        </header>
        <div id="serial-output" ref={output} onScroll={onScroll} className="flex-1 overflow-auto py-2 pr-3 text-xs text-neutral-200">
          {lines.map((line, index) => (
            <Line key={index} text={line} />
          ))}
        </div>
      </aside>
    </>
  );
};
