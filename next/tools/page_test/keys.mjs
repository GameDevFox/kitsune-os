// Drives the video page in headless Chromium with real input events.
import { writeFileSync } from "node:fs";
import { servePage } from "./serve.mjs";

const [debugPort, outDir] = process.argv.slice(2);
// Test frames in place of the network, as headless Chromium can't navigate here.
const STUB = `
  window.frameNumber = 0;
  window.sends = [];
  window.mouseSends = [];
  window.sendStatus = 200;
  window.fetch = async (url, options) => {
    if (url === "/version") return new Response("fixed");
    if (url === "/mouse") {
      window.mouseSends.push(Array.from(new Int16Array(options.body)));
      return new Response("");
    }
    if (url === "/command") {
      window.sends.push({ method: options.method, body: JSON.parse(options.body) });
      return new Response("", { status: window.sendStatus });
    }
    if (url !== "/video") throw new Error("unexpected request for " + url);
    window.streamsOpened = (window.streamsOpened ?? 0) + 1;
    // A few frames, made once and taken in turn, as making a full-size PNG for every one
    // could fall far enough behind that the page took the stream for stalled.
    const FRAMES = 8, STEP = 50;
    window.frameImages ??= [];
    const image_ = async (index) => {
      if (!window.frameImages[index]) {
        const canvas = new OffscreenCanvas(1920, 1080);
        const context = canvas.getContext("2d");
        context.fillStyle = "#000";
        context.fillRect(0, 0, 1920, 1080);
        context.fillStyle = "#ff6000";
        context.fillRect(144, 630, 20, 20);
        context.fillRect(300 + index * STEP, 600, 40, 40);
        window.frameImages[index] = new Uint8Array(await (await canvas.convertToBlob({ type: "image/png" })).arrayBuffer());
      }
      return window.frameImages[index];
    };
    const part = async () => {
      const image = await image_(window.frameNumber++ % FRAMES);
      const head = new TextEncoder().encode("--frame\\r\\nContent-Length: " + image.length + "\\r\\n\\r\\n");
      const whole = new Uint8Array(head.length + image.length + 2);
      whole.set(head);
      whole.set(image, head.length);
      whole.set([13, 10], head.length + image.length);
      return whole;
    };
    const signal = options?.signal;
    return new Response(new ReadableStream({
      start: (controller) => {
        signal?.addEventListener("abort", () => controller.error(new DOMException("stopped", "AbortError")));
      },
      pull: async (controller) => {
        do {
          await new Promise((resolve) => setTimeout(resolve, 30));
        } while (window.streamStopped && !signal?.aborted);
        if (!signal?.aborted) {
          controller.enqueue(await part());
        }
      },
    }));
  };
`;

const targets = await (await fetch(`http://127.0.0.1:${debugPort}/json`)).json();
const target = targets.find((item) => item.type === "page");
const socket = new WebSocket(target.webSocketDebuggerUrl);
await new Promise((resolve, reject) => {
  socket.onopen = resolve;
  socket.onerror = reject;
});

let nextId = 1;
const waiting = new Map();
const errors = [];
socket.onmessage = (message) => {
  const data = JSON.parse(message.data);
  if (data.id && waiting.has(data.id)) {
    waiting.get(data.id)(data);
    waiting.delete(data.id);
  } else if (data.method === "Runtime.exceptionThrown") {
    errors.push(data.params.exceptionDetails.exception?.description ?? data.params.exceptionDetails.text);
  } else if (data.method === "Runtime.consoleAPICalled" && data.params.type === "error") {
    errors.push(JSON.stringify(data.params.args));
  }
};

const send = (method, params = {}) => new Promise((resolve, reject) => {
  const id = nextId++;
  const timer = setTimeout(() => reject(new Error(`no reply to ${method}`)), 10000);
  waiting.set(id, (reply) => { clearTimeout(timer); resolve(reply); });
  socket.send(JSON.stringify({ id, method, params }));
});
const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
const evaluate = async (expression) => {
  const reply = await send("Runtime.evaluate", { expression, returnByValue: true, awaitPromise: true });
  if (reply.result.exceptionDetails) {
    throw new Error(JSON.stringify(reply.result.exceptionDetails));
  }
  return reply.result.result.value;
};
const text = (id) => evaluate(`document.getElementById(${JSON.stringify(id)}).textContent`);
const mouse = (type, x, y, extra = {}) => send("Input.dispatchMouseEvent", { type, x, y, ...extra });
const key = async (name, text_ = name) => {
  await send("Input.dispatchKeyEvent", { type: "keyDown", key: name, text: text_ });
  await send("Input.dispatchKeyEvent", { type: "keyUp", key: name });
};
const view = () => evaluate("kitsune.view()");
const shot = async (name) => {
  const reply = await send("Page.captureScreenshot", { format: "png" });
  writeFileSync(`${outDir}/${name}.png`, Buffer.from(reply.result.data, "base64"));
};

let failures = 0;
const check = (label, passed, detail = "") => {
  failures += passed ? 0 : 1;
  console.log(`${passed ? "PASS" : "*** FAIL"}: ${label} ${detail}`);
};

console.log("connected");
await send("Runtime.enable");
console.log("runtime on");
await send("Page.enable");
console.log("page on");
await send("Emulation.setDeviceMetricsOverride", { width: 1600, height: 900, deviceScaleFactor: 1, mobile: false });
// The stub replaces the network before the page's own scripts run. `/events` stays open,
// so the test can say the kernel booted.
let eventStream = null;
const site = await servePage({
  "/events": (request, response) => {
    response.writeHead(200, { "Content-Type": "text/event-stream", "Cache-Control": "no-store" });
    response.write(": open\n\n");
    eventStream = response;
  },
});
await send("Page.addScriptToEvaluateOnNewDocument", { source: STUB });
await send("Page.navigate", { url: site.url });
console.log("page loaded");
await sleep(2500);

const sends = () => evaluate("window.sends");
const clear = () => evaluate("window.sends = []; 0");
const press = async (name, extra = {}) => {
  await send("Input.dispatchKeyEvent", { type: "keyDown", key: name, text: name, ...extra });
  await send("Input.dispatchKeyEvent", { type: "keyUp", key: name, ...extra });
  await sleep(50);
};
const CTRL = 2;
// What each key should send, as `server/src/command.rs` names it.
const EXPECTED = {
  "1": { op: "show-aki", version: 0 }, "2": { op: "show-aki", version: 1 },
  "3": { op: "show-aki", version: 2 }, "4": { op: "show-aki", version: 3 },
  "5": { op: "cube", renderer: "cpu", switch: "toggle" }, "6": { op: "cube", renderer: "gpu", switch: "toggle" },
  "7": { op: "play", sound: "tone" }, "8": { op: "play", sound: "clip" },
  "9": { op: "print-device-tree" }, "0": { op: "clear" }, "c": { op: "run-checks" },
  "g": { op: "glasses", switch: "toggle" },
  "e": { op: "ears", switch: "toggle" },
  "w": { op: "slide", switch: "toggle" },
};
for (const [name, command] of Object.entries(EXPECTED)) {
  await clear();
  await press(name);
  const got = await sends();
  const same = got.length === 1 && got[0].method === "POST" && JSON.stringify(got[0].body) === JSON.stringify(command);
  check(`${name} sends its command`, same, JSON.stringify(got));
  check(`${name} shows it was sent`, (await text("sent")) === `sent ${name}`, await text("sent"));
}
for (const name of ["q", "y"]) {
  await clear();
  await press(name);
  check(`${name} sends nothing`, (await sends()).length === 0);
}
await clear();
await press("1", { modifiers: CTRL });
check("Ctrl+1 sends nothing", (await sends()).length === 0);
await clear();
await press("2", { autoRepeat: true });
check("a held key doesn't repeat", (await sends()).length === 0);

// The view starts in Fit, which zooming can't knock out of place, nor a change of window.
// Fit and Fill differ only when the window isn't 16:9, so it's 4:3 for a while.
const canvasRatios = () => evaluate(`(() => { const canvas = document.getElementById("screen"); return [canvas.width / 1920, canvas.height / 1080]; })()`);
const setWindow = async (width, height) => {
  await send("Emulation.setDeviceMetricsOverride", { width, height, deviceScaleFactor: 1, mobile: false });
  await sleep(300);
};
check("it starts in Fit", (await view()).mode === "fit");
const fitted = (await view()).zoom;
await evaluate("kitsune.zoomCenter(4); 0");
await press("+");
check("Fit doesn't zoom", (await view()).zoom === fitted, `${(await view()).zoom}`);
await press("0");
await press("1");
check("0 and 1 leave the view alone", (await view()).zoom === fitted);
await setWindow(1200, 900);
check("Fit follows the window", (await view()).zoom === Math.min(...(await canvasRatios())), `${(await view()).zoom}`);
await press("a");
check("a fills", (await view()).mode === "fill" && (await view()).zoom === Math.max(...(await canvasRatios())), JSON.stringify(await view()));
await setWindow(1000, 900);
check("Fill follows the window", (await view()).zoom === Math.max(...(await canvasRatios())), `${(await view()).zoom}`);
await press("x");
await press("+");
const freeZoom = (await view()).zoom;
check("x frees it to zoom", (await view()).mode === "free" && freeZoom === 2 * Math.max(...(await canvasRatios())), JSON.stringify(await view()));
// Around the picture is the page's own striped background, never the black of a screen.
const backdropAt = (x, y) => evaluate(`Array.from(document.getElementById("screen").getContext("2d").getImageData(${x}, ${y}, 1, 1).data.slice(0, 3))`);
// Zoomed out so far that the picture can't reach the corner.
for (let step = 0; step < 3; step++) await press("-");
const outside = await backdropAt(1, 1);
// A grey from the background to its stripe, as the stripes' edges are blended.
const [red, green, blue] = outside;
check("outside the picture is the page's stripes", red === green && green === blue && red >= 0x15 && red <= 0x23, JSON.stringify(outside));
for (let step = 0; step < 3; step++) await press("+");
await setWindow(1600, 900);
check("and a change of window leaves a free view alone", (await view()).zoom === freeZoom, `${(await view()).zoom}`);
await press("z");
check("z fits again", (await view()).mode === "fit" && (await view()).zoom === Math.min(...(await canvasRatios())));

await evaluate("window.sendStatus = 500; 0");
await press("3");
check("a refused send says so", (await text("sent")).includes("couldn't send 3: 500"), await text("sent"));
await evaluate(`window.fetchOld = window.fetch; window.fetch = async (url, o) => { if (url === "/command") throw new Error("offline"); return window.fetchOld(url, o); }; 0`);
await press("3");
check("an unreachable server says so", (await text("sent")).includes("couldn't send 3: offline"), await text("sent"));
// Headless Chromium has no real pointer lock, so this stands in for one.
const move = (x, y) => evaluate(`document.dispatchEvent(new MouseEvent("mousemove", { movementX: ${x}, movementY: ${y} })); 0`);
await move(5, 5);
await sleep(100);
check("the mouse sends nothing until it's captured", (await evaluate("window.mouseSends.length")) === 0);
await evaluate(`Object.defineProperty(document, "pointerLockElement", { configurable: true, get: () => document.getElementById("screen") }); document.dispatchEvent(new Event("pointerlockchange")); 0`);
await move(3, -4);
await move(10, 20);
await sleep(100);
const moves = await evaluate("window.mouseSends");
const total = moves.reduce((sum, [x, y]) => [sum[0] + x, sum[1] + y], [0, 0]);
check("moves add up, and arrive as two numbers", moves.length >= 1 && total[0] === 13 && total[1] === 16, JSON.stringify(moves));
await evaluate("window.mouseSends = []; 0");
await move(40000, -40000);
await sleep(100);
const big = await evaluate("window.mouseSends");
const bigTotal = big.reduce((sum, [x, y]) => [sum[0] + x, sum[1] + y], [0, 0]);
check("a huge move splits rather than wrapping", big.every(([x, y]) => Math.abs(x) <= 32767 && Math.abs(y) <= 32767) && bigTotal[0] === 40000 && bigTotal[1] === -40000, JSON.stringify(big));
await evaluate(`Object.defineProperty(document, "pointerLockElement", { configurable: true, get: () => null }); document.dispatchEvent(new Event("pointerlockchange")); window.mouseSends = []; 0`);
await move(7, 7);
await sleep(100);
check("releasing stops it", (await evaluate("window.mouseSends.length")) === 0);
// The cyan pixel marker, the only thing drawn with strokeRect, stays away while the
// mouse is captured, as it would sit frozen where the pointer was locked. Frames come
// too slowly here to wait for, so draws are made, or caught, directly.
await evaluate(`window.markers = 0; const strokeRect = CanvasRenderingContext2D.prototype.strokeRect; CanvasRenderingContext2D.prototype.strokeRect = function (...args) { window.markers += 1; return strokeRect.apply(this, args); }; 0`);
await mouse("mouseMoved", 600, 300);
await sleep(50);
const markersDrawn = (action) => evaluate(`window.markers = 0; ${action}; window.markers`);
const lock = (on) => `Object.defineProperty(document, "pointerLockElement", { configurable: true, get: () => ${on ? 'document.getElementById("screen")' : "null"} }); document.dispatchEvent(new Event("pointerlockchange"))`;
// Examining pixels is off until asked for.
check("no pixel marker until examining", (await markersDrawn("kitsune.draw()")) === 0);
check("nor a readout", await evaluate(`document.getElementById("readout") === null`));
await press("p");
check("the pixel marker shows on hover", (await markersDrawn("kitsune.draw()")) === 1);
await evaluate(`${lock(true)}; 0`);
check("but not while the mouse is captured", (await markersDrawn("kitsune.draw()")) === 0);
check("and it's back as soon as it's released", (await markersDrawn(lock(false))) === 1);
// The controls only appear when asked for.
const helpHidden = () => evaluate(`getComputedStyle(document.getElementById("help")).display === "none"`);
check("the controls start hidden", await helpHidden());

// A click on the video captures the mouse, and a drag pans it instead.
await evaluate(`window.captures = 0; document.getElementById("screen").requestPointerLock = () => { window.captures += 1; }; 0`);
const drag = async (fromX, toX) => {
  await mouse("mouseMoved", fromX, 300);
  await mouse("mousePressed", fromX, 300, { button: "left", buttons: 1, clickCount: 1 });
  await mouse("mouseMoved", toX, 300, { button: "left", buttons: 1 });
  await mouse("mouseReleased", toX, 300, { button: "left", clickCount: 1 });
  await sleep(50);
};
await drag(400, 400);
check("a click captures the mouse", (await evaluate("window.captures")) === 1);
await drag(400, 402);
check("a slightly shaky click still does", (await evaluate("window.captures")) === 2);
const fitLeft = (await view()).left;
await drag(400, 500);
check("a drag doesn't", (await evaluate("window.captures")) === 2);
check("nor does it pan in Fit", (await view()).left === fitLeft);
await press("x");
await press("+");
const beforePan = (await view()).left;
await drag(400, 500);
check("but it pans in Free", (await view()).left !== beforePan);
await press("z");
await press("m");
check("m captures it", (await evaluate("window.captures")) === 3);
await evaluate(`Object.defineProperty(document, "pointerLockElement", { configurable: true, get: () => document.getElementById("screen") }); 0`);
await drag(400, 400);
check("a click while captured does nothing more", (await evaluate("window.captures")) === 3);
await evaluate(`Object.defineProperty(document, "pointerLockElement", { configurable: true, get: () => null }); 0`);
await press("?");
await mouse("mousePressed", 800, 450, { button: "left", buttons: 1, clickCount: 1 });
await mouse("mouseReleased", 800, 450, { button: "left", clickCount: 1 });
await sleep(50);
check("a click on the controls doesn't", (await evaluate("window.captures")) === 3);
check("no capture button is left", await evaluate(`document.getElementById("capture") === null`));
// A click on the screen beside them closes them instead of taking the mouse.
await mouse("mousePressed", 1500, 120, { button: "left", buttons: 1, clickCount: 1 });
await mouse("mouseReleased", 1500, 120, { button: "left", clickCount: 1 });
await sleep(100);
check("a click on the screen beside them closes them", await helpHidden());
check("rather than capturing the mouse", (await evaluate("window.captures")) === 3);
await press("?");
await press("?");
await press("?");
check("? shows the controls", !(await helpHidden()));
await press("?");
check("? hides them again", await helpHidden());
await press("?");
// A real Esc has no text, unlike the keys `press` is for.
await send("Input.dispatchKeyEvent", { type: "rawKeyDown", key: "Escape", code: "Escape", windowsVirtualKeyCode: 27 });
await send("Input.dispatchKeyEvent", { type: "keyUp", key: "Escape", code: "Escape", windowsVirtualKeyCode: 27 });
await sleep(50);
check("Esc hides them", await helpHidden());
await clear();
await press("?");
check("? isn't sent to the Pi", (await sends()).length === 0);
await press("?");

// Good news fades, but a failure stays.
await evaluate("window.fetch = window.fetchOld; window.sendStatus = 200; 0");
await press("2");
check("a sent key shows", (await text("sent")) === "sent 2", await text("sent"));
await sleep(1700);
check("and then fades", (await text("sent")) === "", await text("sent"));
await evaluate("window.sendStatus = 500; 0");
await press("2");
await sleep(1700);
check("a failure stays", (await text("sent")).includes("couldn't send 2"), await text("sent"));
await evaluate("window.sendStatus = 200; 0");
// One stream stays open, rather than a request per frame.
check("one stream carries all the frames", (await evaluate("window.streamsOpened")) === 1, await evaluate("window.streamsOpened"));
const framesBefore = await evaluate("window.frameNumber");
// Each test frame is a full-size PNG made on the spot, which can take a while.
await sleep(1000);
check("frames keep coming", (await evaluate("window.frameNumber")) > framesBefore);

// A browser that's behind decodes only the newest frame.
const decodes = await evaluate(`(async () => {
  const canvas = new OffscreenCanvas(4, 4);
  canvas.getContext("2d");
  const blob = await canvas.convertToBlob({ type: "image/png" });
  const original = window.createImageBitmap;
  let calls = 0;
  // The test stream is still running, so only this blob's decodes count.
  window.createImageBitmap = (...args) => { calls += args[0] === blob ? 1 : 0; return original(...args); };
  for (let index = 0; index < 8; index++) kitsune.receiveFrame(blob);
  await new Promise((resolve) => setTimeout(resolve, 200));
  window.createImageBitmap = original;
  return calls;
})()`);
check("frames that arrive during a decode are skipped", decodes <= 2, decodes);
await sleep(100);

// Pausing stops the stream, and resuming starts another. A paused picture has an outline
// round the window, so it can't be taken for a live one, the user's idea on 2026-12-11.
const outlined = () => evaluate(`getComputedStyle(document.getElementById("paused-outline")).display !== "none"`);
check("a live picture has no outline", !(await outlined()));
const opened = await evaluate("window.streamsOpened");
await press(" ");
await sleep(150);
check("a paused one has", await outlined());
const pausedAt = await evaluate("window.frameNumber");
await sleep(300);
check("pausing stops the frames", (await evaluate("window.frameNumber")) === pausedAt);
await press(" ");
await sleep(800);
check("and resuming takes it away", !(await outlined()));
check("resuming opens a new stream", (await evaluate("window.streamsOpened")) === opened + 1, await evaluate("window.streamsOpened"));
check("and frames come again", (await evaluate("window.frameNumber")) > pausedAt);
// A frame that finishes decoding after pausing isn't shown, so the held frame stays. The
// test frames are full size, so only this one is 4 pixels wide.
await press(" ");
const shownWhilePaused = await evaluate(`(async () => {
  const canvas = new OffscreenCanvas(4, 4);
  canvas.getContext("2d");
  const blob = await canvas.convertToBlob({ type: "image/png" });
  const original = CanvasRenderingContext2D.prototype.drawImage;
  let drawn = 0;
  CanvasRenderingContext2D.prototype.drawImage = function (image, ...rest) { drawn += image.width === 4 ? 1 : 0; return original.call(this, image, ...rest); };
  kitsune.receiveFrame(blob);
  await new Promise((resolve) => setTimeout(resolve, 300));
  CanvasRenderingContext2D.prototype.drawImage = original;
  return drawn;
})()`);
check("a frame decoded while paused isn't shown", shownWhilePaused === 0, shownWhilePaused);
await press(" ");
await sleep(800);

// The color readout shows while examining, which is still on, and reads the current frame.
await press("z");
const orangeAt = await evaluate(`(() => {
  const { zoom, left, top } = kitsune.view();
  const canvas = document.getElementById("screen");
  return JSON.stringify({ x: (154 * zoom + left) / (canvas.width / innerWidth), y: (640 * zoom + top) / (canvas.height / innerHeight) });
})()`).then(JSON.parse);
await mouse("mouseMoved", orangeAt.x, orangeAt.y);
await sleep(100);
check("the readout gives the color under the pointer", (await text("pixel")).includes("#ff6000"), await text("pixel"));
await press("p");
check("p stops examining", (await markersDrawn("kitsune.draw()")) === 0 && (await evaluate(`document.getElementById("readout") === null`)));

// A stream that goes quiet says so, and gets replaced.
const streamsBeforeSilence = await evaluate("window.streamsOpened");
await evaluate("window.streamStopped = true; 0");
await sleep(3700);
check("a silent stream is reported", (await text("status")).includes("no frame"), await text("status"));
await evaluate("window.streamStopped = false; 0");
await sleep(1500);
check("and it's replaced by a new one", (await evaluate("window.streamsOpened")) > streamsBeforeSilence, await evaluate("window.streamsOpened"));
check("which clears the report", (await text("status")) === "", await text("status"));

// The control panel follows every command sent, from the keys or itself, and goes back to
// how the kernel starts when it boots.
const panel = () => evaluate("kitsune.panel()");
const DEFAULTS = JSON.stringify({ version: 0, pose: "gesture", glasses: false, ears: false, onScreen: true, eyes: "open", mouth: "open", spot: "logo" });
// The keys earlier left glasses on and the GPU cube spinning.
check("the panel has followed the keys so far", JSON.stringify(await panel()) !== DEFAULTS, JSON.stringify(await panel()));
check("the page listens for the kernel's events", eventStream !== null);
eventStream?.write("event: booted\ndata:\n\n");
await sleep(200);
check("a boot puts the panel back as the kernel starts", JSON.stringify(await panel()) === DEFAULTS, JSON.stringify(await panel()));
for (const name of ["2", "g", "6"]) await press(name);
check("then it follows the keys from there", JSON.stringify(await panel()) === JSON.stringify({ version: 1, pose: "gesture", glasses: true, ears: false, onScreen: true, eyes: "open", mouth: "open", spot: "gpu" }), JSON.stringify(await panel()));
await evaluate("window.sendStatus = 500; 0");
await press("g");
check("a send that fails changes nothing", (await panel()).glasses === true);
await evaluate("window.sendStatus = 200; 0");
eventStream?.write("event: booted\ndata:\n\n");
await sleep(200);

/** Clicks an element with real mouse events, at its middle. */
const click = async (id) => {
  const { x, y } = await evaluate(`(({ x, y, width, height }) => ({ x: x + width / 2, y: y + height / 2 }))(document.getElementById(${JSON.stringify(id)}).getBoundingClientRect())`);
  await mouse("mouseMoved", x, y);
  await mouse("mousePressed", x, y, { button: "left", buttons: 1, clickCount: 1 });
  await mouse("mouseReleased", x, y, { button: "left", clickCount: 1 });
  await sleep(300);
};
const capturesBeforeMenu = await evaluate("window.captures");
await press("z");
const fitBeforeMenu = await view();
await click("menu");
check("the menu opens the panel", await evaluate(`document.getElementById("panel") !== null`));
check("and doesn't capture the mouse", (await evaluate("window.captures")) === capturesBeforeMenu);
await clear();
await click("glasses");
await click("spot-cpu");
await click("spot-logo");
await click("eyes-happy");
await click("mouth-large-smile");
const panelSends = JSON.stringify((await sends()).map(({ body }) => body));
const expectedSends = JSON.stringify([
  { op: "glasses", switch: "on" }, { op: "cube", renderer: "cpu", switch: "on" }, { op: "cube", renderer: "cpu", switch: "off" },
  { op: "eyes", eyes: "happy" }, { op: "mouth", mouth: "large-smile" },
]);
check("its controls send what they show, on or off", panelSends === expectedSends, panelSends);
check("and it shows the result", JSON.stringify(await panel()) === JSON.stringify({ version: 0, pose: "gesture", glasses: true, ears: false, onScreen: true, eyes: "happy", mouth: "large-smile", spot: "logo" }), JSON.stringify(await panel()));
await evaluate(`document.getElementById("glasses").focus(); 0`);
const pausedBefore = (await view()).paused;
await press(" ");
check("Space on one of its controls doesn't pause", (await view()).paused === pausedBefore);
await mouse("mousePressed", 1400, 450, { button: "left", buttons: 1, clickCount: 1 });
await mouse("mouseReleased", 1400, 450, { button: "left", clickCount: 1 });
await sleep(300);
check("it stays open while the screen is used", await evaluate(`document.getElementById("panel") !== null`));
// In Fit, the picture fits beside it, never under it.
const covered = await evaluate(`document.getElementById("panel").offsetWidth * (document.getElementById("screen").width / innerWidth)`);
const [canvasWidth, canvasHeight] = await evaluate(`(() => { const canvas = document.getElementById("screen"); return [canvas.width, canvas.height]; })()`);
const besidePanel = await view();
const besideZoom = Math.min((canvasWidth - covered) / 1920, canvasHeight / 1080);
check("Fit leaves the panel's strip clear", covered > 0 && Math.abs(besidePanel.zoom - besideZoom) < 1e-9 && besidePanel.left >= covered - 1e-6, JSON.stringify({ covered, besidePanel }));
await send("Input.dispatchKeyEvent", { type: "rawKeyDown", key: "Escape", code: "Escape", windowsVirtualKeyCode: 27 });
await send("Input.dispatchKeyEvent", { type: "keyUp", key: "Escape", code: "Escape", windowsVirtualKeyCode: 27 });
await sleep(300);
const afterPanel = await view();
check("and has the whole width back once it closes", afterPanel.zoom === fitBeforeMenu.zoom && afterPanel.left === fitBeforeMenu.left, JSON.stringify({ fitBeforeMenu, afterPanel }));

check("no page errors", errors.length === 0, errors.join(" "));
console.log(failures ? `FAILED ${failures}` : "ALL PASS");
process.exit(failures ? 1 : 0);
