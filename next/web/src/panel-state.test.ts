import { describe, expect, test } from "vitest";
import { KEY_COMMANDS, type Command } from "./commands";
import { applyCommand, DEFAULTS, spotCommands, type PanelState } from "./panel-state";

const after = (commands: Command[], from: PanelState = DEFAULTS): PanelState => commands.reduce(applyCommand, from);

describe("the panel's state", () => {
  test("starts as the kernel does", () => {
    expect(DEFAULTS).toEqual({ version: 0, pose: "gesture", glasses: false, ears: false, onScreen: true, eyes: "open", mouth: "open", spot: "logo" });
  });

  test("follows the version shown, and a clear", () => {
    expect(after([{ op: "show-aki", version: 3 }]).version).toBe(3);
    expect(after([{ op: "clear" }]).version).toBeNull();
  });

  test("puts glasses on, off, or the other way", () => {
    expect(after([{ op: "glasses", switch: "toggle" }]).glasses).toBe(true);
    expect(after([{ op: "glasses", switch: "toggle" }, { op: "glasses", switch: "toggle" }]).glasses).toBe(false);
    expect(after([{ op: "glasses", switch: "on" }, { op: "glasses", switch: "on" }]).glasses).toBe(true);
    expect(after([{ op: "glasses", switch: "on" }, { op: "glasses", switch: "off" }]).glasses).toBe(false);
  });

  test("shows one cube at most, as either stops the other", () => {
    expect(after([{ op: "cube", renderer: "cpu", switch: "toggle" }]).spot).toBe("cpu");
    expect(after([{ op: "cube", renderer: "cpu", switch: "toggle" }, { op: "cube", renderer: "gpu", switch: "toggle" }]).spot).toBe("gpu");
    expect(after([{ op: "cube", renderer: "gpu", switch: "on" }, { op: "cube", renderer: "gpu", switch: "toggle" }]).spot).toBe("logo");
    // Turning off the cube that isn't showing still stops the one that is.
    expect(after([{ op: "cube", renderer: "gpu", switch: "on" }, { op: "cube", renderer: "cpu", switch: "off" }]).spot).toBe("logo");
  });

  test("follows the pose, which the version leaves be", () => {
    expect(after([{ op: "pose", pose: "pointing" }, { op: "show-aki", version: 1 }]).pose).toBe("pointing");
  });

  test("slides her off, on, or the other way", () => {
    expect(after([{ op: "slide", switch: "toggle" }]).onScreen).toBe(false);
    expect(after([{ op: "slide", switch: "off" }, { op: "slide", switch: "toggle" }]).onScreen).toBe(true);
    expect(after([{ op: "slide", switch: "off" }, { op: "show-aki", version: 1 }]).onScreen, "a version leaves her off").toBe(false);
  });

  test("puts ears on, off, or the other way", () => {
    expect(after([{ op: "ears", switch: "toggle" }]).ears).toBe(true);
    expect(after([{ op: "ears", switch: "on" }, { op: "ears", switch: "toggle" }]).ears).toBe(false);
    expect(after([{ op: "ears", switch: "on" }, { op: "glasses", switch: "toggle" }]).ears, "glasses leave them be").toBe(true);
  });

  test("keeps the eyes and mouth chosen, through other changes", () => {
    const state = after([{ op: "eyes", eyes: "sparkle" }, { op: "mouth", mouth: "grin" }, { op: "show-aki", version: 2 }, { op: "glasses", switch: "on" }]);
    expect([state.eyes, state.mouth]).toEqual(["sparkle", "grin"]);
  });

  test("isn't changed by sounds or what prints", () => {
    const state = after([{ op: "glasses", switch: "on" }, { op: "show-aki", version: 2 }]);
    expect(after([{ op: "play", sound: "clip" }, { op: "run-checks" }, { op: "print-device-tree" }], state)).toEqual(state);
  });

  test("follows the keys as the panel does", () => {
    expect(after(["2", "g", "6"].map((key) => KEY_COMMANDS[key]))).toEqual({ ...DEFAULTS, version: 1, glasses: true, spot: "gpu" });
  });
});

describe("choosing what sits in the logo's place", () => {
  test("starts a cube by name", () => {
    expect(spotCommands(DEFAULTS, "gpu")).toEqual([{ op: "cube", renderer: "gpu", switch: "on" }]);
  });

  test("brings the logo back by stopping the cube that's showing", () => {
    expect(spotCommands({ ...DEFAULTS, spot: "cpu" }, "logo")).toEqual([{ op: "cube", renderer: "cpu", switch: "off" }]);
  });

  test("sends nothing for what's already there", () => {
    expect(spotCommands({ ...DEFAULTS, spot: "gpu" }, "gpu")).toEqual([]);
    expect(spotCommands(DEFAULTS, "logo")).toEqual([]);
  });

  test("ends in the state asked for", () => {
    for (const from of ["logo", "cpu", "gpu"] as const) {
      for (const to of ["logo", "cpu", "gpu"] as const) {
        const state = { ...DEFAULTS, spot: from };
        expect(after(spotCommands(state, to), state).spot, `${from} to ${to}`).toBe(to);
      }
    }
  });
});
