import { createRoot } from "react-dom/client";

import { App } from "./App";
import "./index.css";

// No StrictMode: it mounts everything twice in development, and the page's stream, mouse
// and version loops start once and run for its whole life.
createRoot(document.getElementById("root")!).render(<App />);
