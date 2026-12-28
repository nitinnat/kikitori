const TEXT = {
  hint: "Drag to move. Drag an edge to resize.",
  done: "Done",
  loading: (name) => `Loading ${name}...`,
  noPack: "No language is installed yet. Choose one under Languages... in the menu bar.",
};

// A finished line stays up this long unless the next one replaces it.
const LINGER_MS = 4000;
// Text shrinks down to this fraction of the chosen size before it would leave the window.
const MIN_FIT = 0.5;

const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;
const caption = document.getElementById("caption");
const lines = document.getElementById("lines");
const translation = document.getElementById("translation");
const problem = document.getElementById("problem");
const status = document.getElementById("status");
let view = {};
let current = null;
let hide;
let sound = true;

function render(next) {
  if (current && next.line < current.line) return;
  // An empty caption clears only a partial of the same line, so the last line stays up
  // until the next one has text.
  if (next.tokens.length === 0) {
    if (current?.line === next.line) clear();
    return;
  }
  // The translation of a line in progress stays up until a newer one replaces it.
  if (current?.line === next.line && next.translation == null && current.translation != null) {
    next.translation = current.translation;
    next.provisional = true;
  }
  current = next;
  linger();
  draw();
}

// A finished line goes away after a while, but not while playback is paused.
function linger() {
  clearTimeout(hide);
  if (current?.is_final && sound) hide = setTimeout(clear, LINGER_MS);
}

function clear() {
  current = null;
  draw();
}

function draw() {
  caption.hidden = !current || !view.captions;
  if (caption.hidden) return;
  translation.textContent = current.translation ?? "";
  translation.classList.toggle("provisional", Boolean(current.provisional));
  // The caption grows upwards from the bottom, so it is too big once its top is cut off.
  let fit = 1;
  do {
    document.body.style.setProperty("--fit", fit);
    layout(current);
    fit -= 0.05;
  } while (caption.getBoundingClientRect().top < 0 && fit >= MIN_FIT);
}

// Script rows, each followed by the romanization of its own tokens.
function layout({ lang, spaced, tokens }) {
  const script = document.createElement("div");
  script.className = "script";
  script.lang = lang;
  const rubies = tokens.map(ruby);
  script.append(...words(rubies, spaced));
  lines.replaceChildren(script);
  if (!view.roman) return;

  const rows = [];
  let top;
  tokens.forEach((token, i) => {
    const y = rubies[i].offsetTop;
    if (y !== top) rows.push([]);
    top = y;
    rows.at(-1).push(i);
  });
  lines.replaceChildren(
    ...rows.flatMap((row) => {
      const script = document.createElement("div");
      script.className = "script";
      script.lang = lang;
      script.append(...words(row.map((i) => rubies[i]), spaced));
      const roman = document.createElement("div");
      roman.className = "roman";
      for (const i of row) {
        if (!tokens[i].roman) continue;
        const span = document.createElement("span");
        span.textContent = tokens[i].roman;
        roman.append(span);
      }
      return [script, roman];
    }),
  );
}

function setView(next) {
  view = next;
  if (!view.captions) current = null;
  const body = document.body.classList;
  body.toggle("no-readings", !view.readings);
  body.toggle("no-translation", !view.translation);
  body.toggle("moving", view.moving);
  document.body.style.setProperty("--scale", view.scale);
  draw();
}

function setStatus({ state, name }) {
  status.textContent = { loading: TEXT.loading(name), no_pack: TEXT.noPack }[state] ?? "";
  status.hidden = !status.textContent;
}

function setProblem(text) {
  problem.textContent = text ?? "";
  problem.hidden = !text;
}

document.addEventListener("mousedown", (e) => {
  if (view.moving && e.button === 0 && e.target.tagName !== "BUTTON") {
    window.__TAURI__.window.getCurrentWindow().startDragging();
  }
});
document.getElementById("done").onclick = () => invoke("menu", { id: "move" });
addEventListener("resize", draw);

listen("caption", (event) => render(event.payload));
listen("sound", (event) => {
  sound = event.payload;
  linger();
});
listen("provisional", ({ payload: [line, text] }) => {
  if (current?.line !== line || (current.is_final && !current.provisional)) return;
  current.translation = text;
  current.provisional = true;
  draw();
});
listen("view", (event) => setView(event.payload));
listen("problem", (event) => setProblem(event.payload));
listen("status", (event) => setStatus(event.payload));
fillText(TEXT);
invoke("get_view").then(setView);
invoke("problem").then(setProblem);
invoke("status").then(setStatus);
