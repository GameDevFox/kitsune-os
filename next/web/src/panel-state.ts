// What the panel shows of the Pi: kept here, in the page, rather than asked of the Pi, as
// the kernel doesn't report its state yet. Every command sent, from a key or the panel,
// moves it along the same way, and the kernel's `booted` event puts it back to the defaults.
// Another page, or a script, sending commands isn't seen here.

import type { Command, Eyes, Mouth, Pose } from "./commands";

/** What sits in the logo's place: the turning logo, or a spinning cube drawn by the CPU or GPU. */
export type Spot = "logo" | "cpu" | "gpu";

export type PanelState = {
  /** Which version of Aki is drawn, or none after a clear. */
  version: 0 | 1 | 2 | 3 | null;
  glasses: boolean;
  /** Her pose: only the original version shows any but the gesture. */
  pose: Pose;
  /** Her cat ears: only the original and x1 versions show them. */
  ears: boolean;
  /** Whether she's on the screen, rather than slid off it, or on her way to either. */
  onScreen: boolean;
  /** Her expression, as chosen: only the original and x1 versions show it. */
  eyes: Eyes;
  mouth: Mouth;
  spot: Spot;
};

/** How the kernel starts. */
export const DEFAULTS: PanelState = { version: 0, pose: "gesture", glasses: false, ears: false, onScreen: true, eyes: "open", mouth: "open", spot: "logo" };

/** The state after the Pi carries out `command`, as `kernel/src/animation.rs` does. */
export const applyCommand = (state: PanelState, command: Command): PanelState => {
  switch (command.op) {
    case "show-aki":
      return { ...state, version: command.version };
    case "glasses": {
      const glasses = command.switch === "toggle" ? !state.glasses : command.switch === "on";
      return { ...state, glasses };
    }
    case "slide": {
      const onScreen = command.switch === "toggle" ? !state.onScreen : command.switch === "on";
      return { ...state, onScreen };
    }
    case "ears": {
      const ears = command.switch === "toggle" ? !state.ears : command.switch === "on";
      return { ...state, ears };
    }
    case "cube": {
      const showing = state.spot === command.renderer;
      const on = command.switch === "toggle" ? !showing : command.switch === "on";
      // The kernel stops whichever cube is running first, so anything but on leaves the logo.
      return { ...state, spot: on ? command.renderer : "logo" };
    }
    case "pose":
      return { ...state, pose: command.pose };
    case "eyes":
      return { ...state, eyes: command.eyes };
    case "mouth":
      return { ...state, mouth: command.mouth };
    case "clear":
      return { ...state, version: null };
    case "play":
    case "run-checks":
    case "print-device-tree":
      return state;
  }
};

/** The commands that put the logo's place into `spot`, from `state`. */
export const spotCommands = (state: PanelState, spot: Spot): Command[] => {
  if (spot === state.spot) return [];
  if (spot === "logo") return state.spot === "logo" ? [] : [{ op: "cube", renderer: state.spot, switch: "off" }];
  return [{ op: "cube", renderer: spot, switch: "on" }];
};
