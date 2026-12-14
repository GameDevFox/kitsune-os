// The control panel, which the menu in the top left slides out: everything the keys do,
// with the Pi's state as the page last knew it, as `panel-state.ts` keeps it. It stays open
// while the screen behind it is used, until its close button, the menu or Esc.

import { Menu } from "lucide-react";
import { useCallback, useEffect, useState, type ReactNode } from "react";

import { Button } from "@/components/ui/button";
import { Separator } from "@/components/ui/separator";
import { Switch } from "@/components/ui/switch";
import { Sheet, SheetContent, SheetDescription, SheetHeader, SheetTitle, SheetTrigger } from "@/components/ui/sheet";
import { ToggleGroup, ToggleGroupItem } from "@/components/ui/toggle-group";
import { EYES, MOUTHS, POSES, type Command, type Eyes, type Mouth, type Pose } from "./commands";
import { spotCommands, type PanelState, type Spot } from "./panel-state";
import type { Mode } from "./viewer";

export type PanelProps = {
  state: PanelState;
  paused: boolean;
  examining: boolean;
  onExamine: () => void;
  /** Sends a command, as its key would, named `label` in what's shown about it. */
  run: (label: string, command: Command) => void;
  onToggleSound: () => void;
  mode: Mode;
  onMode: (mode: Mode) => void;
  onZoomOut: () => void;
  onZoomIn: () => void;
  onActualSize: () => void;
  onPause: () => void;
  /** How wide a strip of the screen the panel covers, in CSS pixels: 0 when it's closed. */
  onCover: (width: number) => void;
};

const VERSIONS = [
  { label: "Original", key: "1" },
  { label: "x1", key: "2" },
  { label: "x2", key: "3" },
  { label: "x4", key: "4" },
] as const;

const SPOTS: { spot: Spot; label: string; key: string }[] = [
  { spot: "logo", label: "Logo", key: "" },
  { spot: "cpu", label: "CPU cube", key: "5" },
  { spot: "gpu", label: "GPU cube", key: "6" },
];

/** A key that does the same, shown beside a control so the panel teaches the keys. */
/** A name like "large-smile" as a label: "Large smile". */
const label = (name: string): string => name.charAt(0).toUpperCase() + name.slice(1).replace("-", " ");

const Key = ({ name }: { name: string }) =>
  name ? <kbd className="ml-1.5 rounded border border-neutral-600 px-1 text-[10px] text-neutral-400">{name}</kbd> : null;

const Section = ({ title, children }: { title: string; children: ReactNode }) => (
  <section className="flex flex-col gap-2">
    <h3 className="text-xs font-semibold uppercase tracking-wide text-orange-400">{title}</h3>
    {children}
  </section>
);

const Row = ({ label, children }: { label: string; children: ReactNode }) => (
  <div className="flex items-center justify-between gap-3">
    <span className="text-neutral-300">{label}</span>
    {children}
  </div>
);

export const Panel = ({ state, paused, examining, onExamine, run, onCover, ...view }: PanelProps) => {
  const [open, setOpen] = useState(false);
  // Closing clears the strip at once, rather than when the panel has slid away.
  useEffect(() => {
    if (!open) onCover(0);
  }, [open, onCover]);
  // Its width follows the window's, so it's measured whenever it changes.
  const measure = useCallback(
    (element: HTMLElement | null) => {
      if (!element) return;
      const observer = new ResizeObserver(() => onCover(element.offsetWidth));
      observer.observe(element);
      return () => observer.disconnect();
    },
    [onCover],
  );
  const choose = (spot: Spot): void => spotCommands(state, spot).forEach((command) => run(spot, command));
  return (
    <Sheet open={open} onOpenChange={setOpen} modal={false}>
      <SheetTrigger asChild>
        <Button id="menu" variant="ghost" size="icon" aria-label="Control panel" className="absolute left-2 top-2 bg-black/50 text-neutral-200">
          <Menu />
        </Button>
      </SheetTrigger>
      <SheetContent
        id="panel"
        ref={measure}
        side="left"
        className="gap-5 overflow-y-auto p-5 font-mono"
        // It stays open while the screen behind it is used.
        onInteractOutside={(event) => event.preventDefault()}
      >
        <SheetHeader className="p-0">
          <SheetTitle>Control panel</SheetTitle>
          <SheetDescription>What the keys do, and the Pi's state as this page last knew it.</SheetDescription>
        </SheetHeader>

        <Section title="Aki">
          <ToggleGroup
            id="versions"
            type="single"
            variant="outline"
            size="sm"
            value={state.version === null ? "" : String(state.version)}
            onValueChange={(value) => value && run(VERSIONS[Number(value)].key, { op: "show-aki", version: Number(value) as 0 | 1 | 2 | 3 })}
          >
            {VERSIONS.map(({ label, key }, version) => (
              <ToggleGroupItem key={label} id={`version-${version}`} value={String(version)}>
                {label}
                <Key name={key} />
              </ToggleGroupItem>
            ))}
          </ToggleGroup>
          <span className="text-neutral-300">Pose</span>
          <ToggleGroup
            type="single"
            variant="outline"
            size="sm"
            className="flex-wrap"
            value={state.pose}
            onValueChange={(value) => value && run(`${value} pose`, { op: "pose", pose: value as Pose })}
          >
            {POSES.map((pose) => (
              <ToggleGroupItem key={pose} id={`pose-${pose}`} value={pose}>{label(pose)}</ToggleGroupItem>
            ))}
          </ToggleGroup>
          <p className="text-xs text-neutral-500">Poses show on the original.</p>
          <Row label="Glasses">
            <span className="flex items-center gap-2">
              <Key name="g" />
              <Switch id="glasses" checked={state.glasses} onCheckedChange={(on) => run("g", { op: "glasses", switch: on ? "on" : "off" })} />
            </span>
          </Row>
          <Row label="Ears">
            <span className="flex items-center gap-2">
              <Key name="e" />
              <Switch id="ears" checked={state.ears} onCheckedChange={(on) => run("e", { op: "ears", switch: on ? "on" : "off" })} />
            </span>
          </Row>
          <p className="text-xs text-neutral-500">Ears and expressions show on the original and x1.</p>
          <Row label="On screen">
            <span className="flex items-center gap-2">
              <Key name="w" />
              <Switch id="on-screen" checked={state.onScreen} onCheckedChange={(on) => run("w", { op: "slide", switch: on ? "on" : "off" })} />
            </span>
          </Row>
          <span className="text-neutral-300">Eyes</span>
          <ToggleGroup
            type="single"
            variant="outline"
            size="sm"
            className="flex-wrap"
            value={state.eyes}
            onValueChange={(value) => value && run(`${value} eyes`, { op: "eyes", eyes: value as Eyes })}
          >
            {EYES.map((eyes) => (
              <ToggleGroupItem key={eyes} id={`eyes-${eyes}`} value={eyes}>{label(eyes)}</ToggleGroupItem>
            ))}
          </ToggleGroup>
          <span className="text-neutral-300">Mouth</span>
          <ToggleGroup
            type="single"
            variant="outline"
            size="sm"
            className="flex-wrap"
            value={state.mouth}
            onValueChange={(value) => value && run(`${value} mouth`, { op: "mouth", mouth: value as Mouth })}
          >
            {MOUTHS.map((mouth) => (
              <ToggleGroupItem key={mouth} id={`mouth-${mouth}`} value={mouth}>{label(mouth)}</ToggleGroupItem>
            ))}
          </ToggleGroup>
        </Section>

        <Section title="In the logo's place">
          <ToggleGroup type="single" variant="outline" size="sm" value={state.spot} onValueChange={(value) => value && choose(value as Spot)}>
            {SPOTS.map(({ spot, label, key }) => (
              <ToggleGroupItem key={spot} id={`spot-${spot}`} value={spot}>
                {label}
                <Key name={key} />
              </ToggleGroupItem>
            ))}
          </ToggleGroup>
        </Section>

        <Section title="Sound">
          <div className="flex flex-wrap gap-1.5">
            <Button variant="secondary" size="sm" onClick={() => run("7", { op: "play", sound: "tone" })}>Test tone<Key name="7" /></Button>
            <Button variant="secondary" size="sm" onClick={() => run("8", { op: "play", sound: "clip" })}>Voice clip<Key name="8" /></Button>
            <Button variant="secondary" size="sm" onClick={view.onToggleSound}>Listen<Key name="s" /></Button>
          </div>
        </Section>

        <Section title="System">
          <div className="flex flex-wrap gap-1.5">
            <Button variant="secondary" size="sm" onClick={() => run("c", { op: "run-checks" })}>Run checks<Key name="c" /></Button>
            <Button variant="secondary" size="sm" onClick={() => run("9", { op: "print-device-tree" })}>Device tree<Key name="9" /></Button>
            <Button variant="secondary" size="sm" onClick={() => run("0", { op: "clear" })}>Clear screen<Key name="0" /></Button>
          </div>
        </Section>

        <Separator />

        <Section title="View">
          <ToggleGroup type="single" variant="outline" size="sm" value={view.mode} onValueChange={(value) => value && view.onMode(value as Mode)}>
            <ToggleGroupItem id="mode-fit" value="fit">Fit<Key name="z" /></ToggleGroupItem>
            <ToggleGroupItem id="mode-fill" value="fill">Fill<Key name="a" /></ToggleGroupItem>
            <ToggleGroupItem id="mode-free" value="free">Free<Key name="x" /></ToggleGroupItem>
          </ToggleGroup>
          <p className="text-xs text-neutral-500">Fit and Fill stay put. Free zooms and drags.</p>
          <div className="flex flex-wrap gap-1.5">
            <Button id="out" variant="secondary" size="sm" disabled={view.mode !== "free"} onClick={view.onZoomOut}>-</Button>
            <Button id="in" variant="secondary" size="sm" disabled={view.mode !== "free"} onClick={view.onZoomIn}>+</Button>
            <Button id="actual" variant="secondary" size="sm" onClick={view.onActualSize}>1:1</Button>
            <Button id="pause" variant={paused ? "destructive" : "secondary"} size="sm" onClick={view.onPause}>
              {paused ? "Paused" : "Pause"}
              <Key name="Space" />
            </Button>
            <Button id="examine" variant={examining ? "default" : "secondary"} size="sm" onClick={onExamine}>
              Examine pixels
              <Key name="p" />
            </Button>
          </div>
        </Section>
      </SheetContent>
    </Sheet>
  );
};
