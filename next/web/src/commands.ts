// Commands for the Pi, by name. The server turns each into its opcode and refuses any it
// doesn't know exactly: see `server/src/command.rs`, which these must match.

export type Switch = "off" | "on" | "toggle";
export const EYES = ["open", "happy", "sparkle", "embarrassed", "angry"] as const;
export type Eyes = (typeof EYES)[number];
export const MOUTHS = ["open", "closed", "smile", "large-smile", "grin", "pout", "angry"] as const;
export type Mouth = (typeof MOUTHS)[number];
export const POSES = ["gesture", "pointing", "joined-hands", "relaxed-hands"] as const;
export type Pose = (typeof POSES)[number];

export type Command =
  | { op: "show-aki"; version: 0 | 1 | 2 | 3 }
  | { op: "glasses"; switch: Switch }
  | { op: "ears"; switch: Switch }
  | { op: "slide"; switch: Switch }
  | { op: "cube"; renderer: "cpu" | "gpu"; switch: Switch }
  | { op: "play"; sound: "tone" | "clip" }
  | { op: "clear" }
  | { op: "run-checks" }
  | { op: "print-device-tree" }
  | { op: "eyes"; eyes: Eyes }
  | { op: "mouth"; mouth: Mouth }
  | { op: "pose"; pose: Pose };

/** Keys that go to the Pi, rather than controlling this page, as the commands they stand for. */
export const KEY_COMMANDS: Readonly<Record<string, Command>> = {
  "1": { op: "show-aki", version: 0 },
  "2": { op: "show-aki", version: 1 },
  "3": { op: "show-aki", version: 2 },
  "4": { op: "show-aki", version: 3 },
  g: { op: "glasses", switch: "toggle" },
  e: { op: "ears", switch: "toggle" },
  w: { op: "slide", switch: "toggle" },
  "5": { op: "cube", renderer: "cpu", switch: "toggle" },
  "6": { op: "cube", renderer: "gpu", switch: "toggle" },
  "7": { op: "play", sound: "tone" },
  "8": { op: "play", sound: "clip" },
  "9": { op: "print-device-tree" },
  "0": { op: "clear" },
  c: { op: "run-checks" },
};

/** Whether a command's result is heard, so sound is turned on first, to hear it from its start. */
export const isHeard = (command: Command): boolean => command.op === "play";

/** Sends a command, and returns what to show about it: `label` names it to the user. */
export const sendCommand = async (label: string, command: Command): Promise<{ text: string; ok: boolean }> => {
  try {
    const response = await fetch("/command", { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify(command) });
    return response.ok ? { text: `sent ${label}`, ok: true } : { text: `couldn't send ${label}: ${response.status}`, ok: false };
  } catch (error) {
    return { text: `couldn't send ${label}: ${error instanceof Error ? error.message : String(error)}`, ok: false };
  }
};
