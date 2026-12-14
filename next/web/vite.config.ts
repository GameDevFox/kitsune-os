// The page for `cargo server`, which serves what this builds into `dist/`. `npm run dev`
// serves it with hot reloading instead, on every interface, and passes the server's own
// paths through to it, so the page works against the real Pi while it's being changed.
import path from "node:path";
import tailwindcss from "@tailwindcss/vite";
import react from "@vitejs/plugin-react";
import { defineConfig } from "vite";

/** Where `cargo server` answers. */
const SERVER = "http://127.0.0.1:8766";
const SERVER_PATHS = ["/command", "/mouse", "/video", "/audio", "/events", "/serial", "/version", "/frame.jpg", "/send"];

export default defineConfig({
  plugins: [react(), tailwindcss()],
  resolve: { alias: { "@": path.resolve(import.meta.dirname, "src") } },
  server: {
    host: true,
    proxy: Object.fromEntries(SERVER_PATHS.map((route) => [route, SERVER])),
  },
  build: {
    // Names without hashes, so the server's list of files stays the same from build to build.
    rollupOptions: {
      output: {
        entryFileNames: "assets/[name].js",
        chunkFileNames: "assets/[name].js",
        assetFileNames: "assets/[name][extname]",
      },
    },
  },
});
