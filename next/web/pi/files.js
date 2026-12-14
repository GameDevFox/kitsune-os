// TaigaFS's files, from the Pi's /files: a name, a tab and a length a line. Each name links
// to /files/<name>, which downloads it. Refreshed on load and on the button, as the
// editor saves its program while the page is open.
"use strict";

// In a block, as plain scripts share one scope, and console.js has names of its own.
{
const KILOBYTE = 1024;
const UNITS = ["bytes", "KB", "MB", "GB"];

const table = document.getElementById("files");
const state = document.getElementById("files-state");
const refresh = document.getElementById("files-refresh");

const size = (bytes) => {
  let value = bytes;
  let unit = 0;
  while (value >= KILOBYTE && unit < UNITS.length - 1) {
    value /= KILOBYTE;
    unit += 1;
  }
  return unit === 0 ? `${value} ${UNITS[0]}` : `${value.toFixed(1)} ${UNITS[unit]}`;
};

const row = (name, length) => {
  const tr = document.createElement("tr");
  const link = document.createElement("a");
  link.href = `/files/${encodeURIComponent(name)}`;
  link.download = name;
  link.textContent = name;
  const nameCell = document.createElement("td");
  nameCell.append(link);
  const sizeCell = document.createElement("td");
  sizeCell.className = "size";
  sizeCell.textContent = size(length);
  tr.append(nameCell, sizeCell);
  return tr;
};

const load = async () => {
  state.textContent = "loading";
  try {
    const response = await fetch("/files", { cache: "no-store" });
    if (!response.ok) throw new Error(`${response.status}`);
    const files = (await response.text())
      .split("\n")
      .filter((line) => line.includes("\t"))
      .map((line) => line.split("\t"))
      .map(([name, length]) => row(name, Number(length)));
    table.replaceChildren(...files);
    state.textContent = files.length === 1 ? "1 file" : `${files.length} files`;
  } catch (error) {
    state.textContent = `couldn't list them (${error.message})`;
  }
};

refresh.addEventListener("click", load);
load();
}
