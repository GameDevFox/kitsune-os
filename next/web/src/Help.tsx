// The overlay `?` shows: the keys and the stream's rate. The controls themselves are in the
// panel, and the pixel readout shows while examining. Hidden rather than removed.

import type { ReactNode } from "react";

import { cn } from "@/lib/utils";

export type HelpProps = {
  open: boolean;
  rate: string;
};

const VIEW_KEYS: [string, string][] = [
  ["z", "Fit: the whole picture, as large as it goes, kept that way"],
  ["a", "Fill: the window covered, cropping what doesn't fit, kept that way"],
  ["x", "Free: zoom and drag it as you like"],
  ["+ and -, or the wheel", "Zoom, in Free mode"],
  ["Drag", "Pan, in Free mode"],
  ["Space", "Hold this frame"],
  ["f", "Fullscreen"],
  ["p", "Examine pixels: mark the one under the pointer and read its color. Again to stop"],
  ["s", "Hear the Pi's headphone jack, through this PC's line-in. Again to stop"],
  ["?", "Show or hide this"],
  ["The menu, top left", "The control panel: all of these, and the Pi's state"],
  ["The button, top right", "The serial output, over the screen; drag its edge to resize"],
];

const PI_KEYS: [string, ReactNode][] = [
  ["Click or m", "Move the Pi's cursor with your mouse. Esc gives it back"],
  ["1", "Draw the original Aki"],
  ["2, 3, 4", "Draw her at x1, x2, x4"],
  ["g", "Put her glasses on, or take them off"],
  ["e", "Put her cat ears on, or take them off: the original and x1 only"],
  ["w", "Slide her off the screen, or back on"],
  ["5", "Spin a cube with the CPU"],
  ["6", "Spin a cube with the GPU"],
  ["7", "Play a test tone from the headphone jack, higher on the left. Turns sound on"],
  ["8", <>Play the voice clip that <code>tools/voice.py</code> loaded. Turns sound on</>],
  ["9", "Print the device tree over serial, which takes several seconds"],
  ["0", "Clear the screen"],
  ["c", "Run the drivers' checks, about 1.6 s, with results over serial"],
];

const Heading = ({ children }: { children: ReactNode }) => <h2 className="mb-1.5 mt-3 text-sm font-semibold text-orange-400 first:mt-0">{children}</h2>;

const Keys = ({ rows }: { rows: [string, ReactNode][] }) => (
  <table>
    <tbody>
      {rows.map(([keys, meaning]) => (
        <tr key={keys}>
          <td className="whitespace-nowrap py-0.5 pr-3 text-orange-400">{keys}</td>
          <td className="py-0.5">{meaning}</td>
        </tr>
      ))}
    </tbody>
  </table>
);

export const Help = (props: HelpProps) => {
  return (
    <div
      id="help"
      className={cn(
        "absolute left-1/2 top-1/2 max-h-[90%] -translate-x-1/2 -translate-y-1/2 overflow-auto rounded-md border border-neutral-600 bg-black/90 px-5 py-4",
        !props.open && "hidden",
      )}
    >
      <Heading>View</Heading>
      <Keys rows={VIEW_KEYS} />
      <Heading>Sent to the Pi</Heading>
      <Keys rows={PI_KEYS} />
      <Heading>Stream</Heading>
      <div id="rate">{props.rate}</div>
    </div>
  );
};
