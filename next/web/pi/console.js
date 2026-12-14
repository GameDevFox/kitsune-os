// The Pi's console, over a WebSocket to /console: its recent output, then what's new, and
// what's typed here goes to it as input, as if over serial. Reconnects when it drops, as
// it does when the Pi reboots.
"use strict";

const RECONNECT_MS = 1000;
// Kept on the page, so a long session doesn't grow without end.
const MOST_CHARACTERS = 200000;
// Packets travel alongside the text, and only text belongs here: control characters but
// newlines and tabs, and anything that didn't decode.
const UNPRINTABLE = /[\u0000-\u0008\u000b-\u001f\u007f�]/g;
// Close enough to the bottom to count as following new output.
const FOLLOW_SLACK_PX = 24;

const output = document.getElementById("console");
const state = document.getElementById("console-state");
const form = document.getElementById("console-input");
const line = document.getElementById("console-line");
let socket = null;

const showState = (text) => {
  state.textContent = text;
};

const append = (text) => {
  const following = output.scrollHeight - output.scrollTop - output.clientHeight < FOLLOW_SLACK_PX;
  output.textContent = (output.textContent + text.replace(UNPRINTABLE, "")).slice(-MOST_CHARACTERS);
  if (following) output.scrollTop = output.scrollHeight;
};

const connect = () => {
  const decoder = new TextDecoder();
  socket = new WebSocket(`ws://${location.host}/console`);
  socket.binaryType = "arraybuffer";
  socket.onopen = () => {
    // The Pi sends its history first, which would repeat what's shown.
    output.textContent = "";
    showState("live");
  };
  socket.onmessage = (event) => append(decoder.decode(event.data, { stream: true }));
  socket.onclose = () => {
    showState("reconnecting");
    setTimeout(connect, RECONNECT_MS);
  };
};

form.addEventListener("submit", (event) => {
  event.preventDefault();
  if (socket?.readyState === WebSocket.OPEN) {
    socket.send(`${line.value}\n`);
    line.value = "";
  }
});

connect();
