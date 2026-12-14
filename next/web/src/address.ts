// The view in the page's address, so a link opens on a particular spot, and reloading when
// the server has a newer page, into the same view: #mode=fit or #mode=fill for a locked
// mode, or #zoom=8&x=60&y=530 for a particular view, which opens in Free mode.

import type { Mode, Point, View } from "./viewer";

/** How often an open page asks whether the server has a newer version of it. */
const VERSION_CHECK_MS = 1000;

/** What the address asks for: a locked mode, or a particular view, if anything. */
export const addressView = (): { mode: Mode } | { view: View; hover: Point | null } | null => {
  const parameters = new URLSearchParams(location.hash.slice(1));
  const mode = parameters.get("mode");
  if (mode === "fit" || mode === "fill") {
    return { mode };
  }
  if (!parameters.has("zoom")) {
    return null;
  }
  const zoom = Number(parameters.get("zoom"));
  const view = { zoom, left: -Number(parameters.get("x") || 0) * zoom, top: -Number(parameters.get("y") || 0) * zoom };
  const hover = parameters.has("hx") ? { x: Number(parameters.get("hx")), y: Number(parameters.get("hy")) } : null;
  return { view, hover };
};

/** Reloads into the same mode, and in Free mode the same view, which the address carries across. */
const reloadInPlace = ({ zoom, left, top }: View, mode: Mode): void => {
  history.replaceState(null, "", mode === "free" ? `#zoom=${zoom}&x=${-left / zoom}&y=${-top / zoom}` : `#mode=${mode}`);
  location.reload();
};

/**
 * Reloads when the server has a newer page, but only once `canReload` says so: not while
 * paused, as that would lose the frame being studied, nor while fullscreen, as only a
 * keypress can re-enter it, nor while the mouse is captured, which a reload would release.
 */
export const watchVersion = async (canReload: () => boolean, view: () => View, mode: () => Mode): Promise<void> => {
  let loaded: string | null = null;
  for (;;) {
    try {
      const response = await fetch("/version", { cache: "no-store" });
      if (response.ok) {
        const version = await response.text();
        loaded ??= version;
        if (version !== loaded && canReload()) {
          reloadInPlace(view(), mode());
        }
      }
    } catch {
      // The server is restarting, or unreachable. Keep asking.
    }
    await new Promise((resolve) => setTimeout(resolve, VERSION_CHECK_MS));
  }
};
