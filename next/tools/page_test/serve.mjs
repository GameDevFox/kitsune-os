// Serves the built page, `web/dist` or PAGE_DIST, on this machine only, for the browser
// tests, with any paths a test wants to answer itself. Nothing here reaches the Pi.
import { createServer } from "node:http";
import { readFile } from "node:fs/promises";
import { extname, join, normalize } from "node:path";
import { fileURLToPath } from "node:url";

export const DIST = process.env.PAGE_DIST ?? fileURLToPath(new URL("../../web/dist", import.meta.url));
const TYPES = { ".html": "text/html", ".js": "text/javascript", ".css": "text/css", ".woff2": "font/woff2" };

/** Serves `/` and `/assets/...` from the build, and `handlers[path](request, response)` before that. */
export const servePage = async (handlers = {}) => {
  const site = createServer(async (request, response) => {
    const path = new URL(request.url, "http://localhost").pathname;
    if (handlers[path]) return handlers[path](request, response);
    const file = path === "/" ? "index.html" : path.startsWith("/assets/") ? normalize(path.slice(1)) : null;
    if (file === null || file.startsWith("..")) {
      response.statusCode = 404;
      return response.end("not part of the page");
    }
    try {
      const contents = await readFile(join(DIST, file));
      response.setHeader("Content-Type", TYPES[extname(file)] ?? "application/octet-stream");
      response.end(contents);
    } catch {
      response.statusCode = 404;
      response.end(`not built: ${file}`);
    }
  });
  await new Promise((resolve) => site.listen(0, "127.0.0.1", resolve));
  return { url: `http://127.0.0.1:${site.address().port}/`, close: () => site.close() };
};
