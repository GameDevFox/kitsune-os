// The page: the Pi's screen, with zoom and pan, keys that send it commands, a captured
// mouse for its cursor, its sound, and the overlay `?` shows. The pieces that run all the
// time live outside React, in `viewer.ts`, `video.ts` and the rest, and this wires them up.

import { useCallback, useEffect, useRef, useState } from "react";

import { addressView, watchVersion } from "./address";
import { isHeard, KEY_COMMANDS, sendCommand, type Command } from "./commands";
import { Help } from "./Help";
import { startMouse } from "./mouse";
import { Panel } from "./Panel";
import { SerialPanel } from "./SerialPanel";
import { applyCommand, DEFAULTS, type PanelState } from "./panel-state";
import { attachScreen } from "./screen";
import type { Report } from "./sound";
import { startVideo, type Video } from "./video";
import { createViewer, ZOOM_STEP, type Mode, type Pixel, type View, type Viewer } from "./viewer";

/** How long good news stays up. Failures stay until the next one. */
const SENT_NOTICE_MS = 1500;
/** How long the hint about `?` stays up after the page loads. */
const HINT_MS = 5000;

/** What tests and a curious person at the console can reach. */
declare global {
  interface Window {
    kitsune?: {
      view: () => View & { paused: boolean; mode: Mode };
      setView: (view: View) => void;
      zoomCenter: (factor: number) => void;
      draw: () => void;
      receiveFrame: (frame: Blob) => void;
      panel: () => PanelState;
    };
  }
}

/** The sound player, loaded only once wanted. */
const loadSound = () => import("./sound");

const toggleFullscreen = (): void => {
  if (document.fullscreenElement) {
    document.exitFullscreen();
  } else {
    document.documentElement.requestFullscreen();
  }
};

export const App = () => {
  const canvas = useRef<HTMLCanvasElement>(null);
  const viewer = useRef<Viewer | null>(null);
  const video = useRef<Video | null>(null);
  const paused = useRef(false);
  const helpOpen = useRef(false);
  const examining = useRef(false);
  const sentTimer = useRef<ReturnType<typeof setTimeout> | undefined>(undefined);
  const [isPaused, setIsPaused] = useState(false);
  const [isHelpOpen, setIsHelpOpen] = useState(false);
  const [isExamining, setIsExamining] = useState(false);
  const [mode, setMode] = useState<Mode>("fit");
  const [status, setStatus] = useState("");
  const [sent, setSent] = useState("");
  const [rate, setRate] = useState("measuring");
  const [zoom, setZoom] = useState(1);
  const [pixel, setPixel] = useState<Pixel | null>(null);
  const [hintGone, setHintGone] = useState(false);
  const [panel, setPanel] = useState<PanelState>(DEFAULTS);
  const panelState = useRef<PanelState>(DEFAULTS);
  panelState.current = panel;

  const showSent: Report = (text, fades) => {
    clearTimeout(sentTimer.current);
    setSent(text);
    if (fades) {
      sentTimer.current = setTimeout(() => setSent(""), SENT_NOTICE_MS);
    }
  };

  const setPaused = (value: boolean): void => {
    paused.current = value;
    setIsPaused(value);
    // Nothing needs sending until it resumes.
    if (value) video.current?.abort();
  };

  const setHelp = (open: boolean): void => {
    helpOpen.current = open;
    setIsHelpOpen(open);
  };

  const setExamining = (on: boolean): void => {
    examining.current = on;
    setIsExamining(on);
    viewer.current?.setExamining(on);
  };

  const captureMouse = (): void => {
    canvas.current?.requestPointerLock();
  };

  const soundFailed = (error: Error): void => showSent(`couldn't load the sound player: ${error.message}`, false);

  /**
   * Sends a command, from a key or the panel, turning sound on first if it makes one, so
   * it's heard from its start. The panel follows it once it's sent.
   */
  const run = (label: string, command: Command): void => {
    const send = () =>
      sendCommand(label, command).then(({ text, ok }) => {
        showSent(text, ok);
        if (ok) setPanel((state) => applyCommand(state, command));
      });
    if (isHeard(command)) {
      loadSound()
        .then(({ startSound }) => startSound(showSent))
        .catch(soundFailed)
        .finally(send);
    } else send();
  };

  // The browser remembers the key or click, which it needs before playing.
  const toggleSound = (): void => {
    loadSound()
      .then(({ toggleSound }) => toggleSound(showSent))
      .catch(soundFailed);
  };

  // Stable, so the panel only measures itself again when it opens.
  const cover = useCallback((width: number) => viewer.current?.setCovered(width), []);

  // Everything that runs for the page's whole life, started once.
  useEffect(() => {
    const view = createViewer(canvas.current!, setZoom, setPixel, setMode);
    viewer.current = view;
    video.current = startVideo({ isPaused: () => paused.current, onImage: view.show, onStatus: setStatus, onRate: setRate });
    // While the overlay is open, a click on the screen closes it, rather than taking the mouse.
    const clickScreen = (): void => (helpOpen.current ? setHelp(false) : captureMouse());
    const detach = attachScreen(canvas.current!, view, clickScreen);
    // A locked mode stays locked through both, as resizing works it out again.
    const onResize = (): void => view.resize();
    document.addEventListener("fullscreenchange", onResize);
    window.addEventListener("resize", onResize);
    view.resize();
    const fromAddress = addressView();
    if (fromAddress && "mode" in fromAddress) {
      view.setMode(fromAddress.mode);
    } else if (fromAddress) {
      view.setHover(fromAddress.hover);
      view.setView(fromAddress.view);
      // A link to a pixel means to look at it.
      if (fromAddress.hover) setExamining(true);
    }
    startMouse();
    watchVersion(() => !paused.current && !document.fullscreenElement && !document.pointerLockElement, view.view, view.mode);
    setTimeout(() => setHintGone(true), HINT_MS);
    const stream = video.current;
    window.kitsune = {
      view: () => ({ ...view.view(), paused: paused.current, mode: view.mode() }),
      setView: view.setView,
      zoomCenter: view.zoomCenter,
      draw: view.draw,
      receiveFrame: stream.receiveFrame,
      panel: () => panelState.current,
    };
    // The kernel starting afresh puts everything back as it starts.
    const events = new EventSource("/events");
    events.addEventListener("booted", () => setPanel(DEFAULTS));
    return () => {
      detach();
      events.close();
      document.removeEventListener("fullscreenchange", onResize);
      window.removeEventListener("resize", onResize);
    };
    // Started once: these modules keep running, and read what changes through refs.
  }, []);

  useEffect(() => {
    const onKey = (event: KeyboardEvent): void => {
      const view = viewer.current!;
      // Space and Enter belong to a control that has the focus, such as one in the panel.
      const onControl = event.target instanceof Element && event.target.closest("button, [role=radio], input") !== null;
      if ((event.key === " " || event.key === "Enter") && onControl) return;
      const command = Object.hasOwn(KEY_COMMANDS, event.key) ? KEY_COMMANDS[event.key] : undefined;
      if (command) {
        // Leave browser shortcuts like Ctrl+1 alone. A held key doesn't repeat, as the Pi
        // can't read serial while it's drawing.
        if (event.repeat || event.ctrlKey || event.metaKey || event.altKey) return;
        run(event.key, command);
      } else if (event.key === "+" || event.key === "=") view.zoomCenter(ZOOM_STEP);
      else if (event.key === "-") view.zoomCenter(1 / ZOOM_STEP);
      else if (event.key === "z") view.setMode("fit");
      else if (event.key === "a") view.setMode("fill");
      else if (event.key === "x") view.setMode("free");
      else if (event.key === " ") {
        event.preventDefault();
        setPaused(!paused.current);
      } else if (event.key === "f") toggleFullscreen();
      else if (event.key === "m") captureMouse();
      else if (event.key === "p") setExamining(!examining.current);
      else if (event.key === "s") toggleSound();
      else if (event.key === "?") setHelp(!helpOpen.current);
      else if (event.key === "Escape") setHelp(false);
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  });

  const view = viewer.current;
  return (
    <div className="fixed inset-0 overflow-hidden bg-black font-mono text-sm text-neutral-300">
      <canvas id="screen" ref={canvas} className="absolute inset-0 size-full cursor-crosshair touch-none" />
      {/* Round the window while paused, so a held frame can't pass for the live screen. */}
      <div id="paused-outline" className={`pointer-events-none absolute inset-0 border-4 border-amber-400 ${isPaused ? "" : "hidden"}`} />
      <div id="notice" className="pointer-events-none absolute bottom-2 left-2 flex flex-col gap-0.5 [text-shadow:0_0_3px_#000,0_0_3px_#000]">
        {isExamining && (
          <div id="readout" className="flex flex-wrap items-center gap-1.5">
            <span id="zoom">{`${Math.round(zoom * 100) / 100}x`}</span>
            <span id="swatch" className="inline-block size-3.5 border border-neutral-400" style={{ background: pixel ? `#${pixel.hex}` : undefined }} />
            <span id="pixel">{pixel ? `x=${pixel.x} y=${pixel.y} #${pixel.hex} rgb(${pixel.rgb.join(",")})` : "hover over a pixel"}</span>
          </div>
        )}
        <span id="status" className="empty:hidden">{status}</span>
        <span id="sent" className="empty:hidden">{sent}</span>
      </div>
      <div
        id="hint"
        className={`pointer-events-none absolute bottom-2 right-2 text-neutral-400 transition-opacity duration-1000 [text-shadow:0_0_3px_#000,0_0_3px_#000] ${hintGone ? "gone opacity-0" : ""}`}
      >
        ? for controls
      </div>
      <Help open={isHelpOpen} rate={rate} />
      <SerialPanel />
      <Panel
        state={panel}
        paused={isPaused}
        examining={isExamining}
        onExamine={() => setExamining(!examining.current)}
        run={run}
        onToggleSound={toggleSound}
        onZoomOut={() => view?.zoomCenter(1 / ZOOM_STEP)}
        onZoomIn={() => view?.zoomCenter(ZOOM_STEP)}
        mode={mode}
        onMode={(next) => view?.setMode(next)}
        onActualSize={() => {
          view?.setMode("free");
          view?.zoomCenter(1 / view.view().zoom);
        }}
        onPause={() => setPaused(!paused.current)}
        onCover={cover}
      />
    </div>
  );
};
