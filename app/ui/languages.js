const TEXT = {
  title: "Languages",
  what:
    "Live captions for whatever this computer is playing: each line as it is written, how to read it, and a translation.",
  local:
    "Everything runs on this computer. Each language needs its models downloaded once, and no audio or text ever leaves this computer.",
  choose: "Choose a language to download.",
  ready: "Captions appear at the bottom of the screen while something is playing. Turn them on or off from the menu bar icon.",
  sizes: (download, installed) => `${download} download, ${installed} on disk`,
  inUse: "In use",
  loading: "Loading...",
  installed: "Installed",
  download: "Download",
  resume: "Resume download",
  retry: "Try again",
  update: "Update",
  cancel: "Cancel",
  use: "Use",
  remove: "Remove",
  confirmRemove: (size) => `Remove and free ${size}`,
  partial: (done, total) => `${done} of ${total} downloaded. The download continues where it stopped.`,
  overall: (percent) => `Overall: ${percent}%`,
  file: (n, count, purpose, stage) => `File ${n} of ${count}: ${purpose}, ${stage}`,
  stages: { download: "downloading", unpack: "unpacking" },
  starting: "Starting...",
  eta: (seconds) =>
    seconds < 60
      ? "Less than a minute left"
      : seconds < 90
        ? "About a minute left"
        : seconds < 5400
        ? `About ${Math.round(seconds / 60)} minutes left`
        : `About ${Math.round(seconds / 3600)} hours left`,
  failures: {
    network: () =>
      "The download stopped: this computer could not reach the server. Check the internet connection and try again; it continues where it stopped.",
    space: ({ needed, available }) =>
      `There is not enough disk space. This needs ${size(needed)} more and ${size(available)} is free. Free some space and try again.`,
    checksum: () =>
      "A downloaded file was damaged, so it was deleted. Try again to download it once more.",
    other: () => "The installation stopped.",
  },
  credits: "Licences and credits",
  creditLine: (purpose, licence) => `${purpose} (${licence})`,
};

// The estimate uses the speed over this much recent time.
const RATE_WINDOW_MS = 20000;

const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;
const list = document.getElementById("packs");
const hint = document.getElementById("hint");
// Per pack id: its entry, its progress elements, and recent [time, bytes] samples.
const packs = new Map();
let status = {};

function size(bytes) {
  return bytes >= 1e9 ? `${(bytes / 1e9).toFixed(1)} GB` : `${Math.max(1, Math.round(bytes / 1e6))} MB`;
}

function element(tag, props = {}, ...children) {
  const e = Object.assign(document.createElement(tag), props);
  e.append(...children);
  return e;
}

function button(key, text, onclick) {
  const b = element("button", { textContent: text, onclick });
  b.dataset.key = key;
  return b;
}

async function load() {
  const focused = document.activeElement?.dataset?.key;
  const entries = await invoke("languages");
  list.replaceChildren(...entries.map(render));
  if (focused) list.querySelector(`[data-key="${focused}"]`)?.focus();
  hint.textContent = entries.some((e) => e.installed) ? TEXT.ready : TEXT.choose;
}

function render(entry) {
  const { pack, installed, update, active, downloaded, job } = entry;
  const id = pack.id;
  const item = { entry, samples: job?.running ? (packs.get(id)?.samples ?? []) : [] };
  packs.set(id, item);

  const head = element("div", { className: "head" }, element("h2", { textContent: pack.name }));
  if (installed) {
    const badge = !active ? TEXT.installed : status.state === "loading" ? TEXT.loading : TEXT.inUse;
    head.append(element("span", { className: "badge", textContent: badge }));
  }
  const sizes = TEXT.sizes(size(entry.download_size), size(entry.installed_size));
  const li = element("li", {}, head, element("p", { className: "sizes", textContent: sizes }));

  const actions = element("div", { className: "actions" });
  if (job?.running) {
    item.overall = bar();
    item.file = bar();
    item.eta = element("p", { className: "detail" });
    li.append(item.overall.wrap, item.file.wrap, item.eta);
    actions.append(button(`${id}:cancel`, TEXT.cancel, () => invoke("cancel", { id })));
    progress(id, job.progress);
  } else {
    const message = element("p", { className: "message" });
    message.setAttribute("role", "status");
    const detail = element("p", { className: "detail" });
    if (job?.failure) {
      message.classList.add("error");
      message.textContent = TEXT.failures[job.failure.kind](job.failure);
      detail.textContent = job.failure.detail ?? "";
    } else if (!installed && downloaded > 0) {
      message.textContent = TEXT.partial(size(downloaded), size(entry.download_size));
    }
    li.append(message, detail);
    if (!installed || update) {
      const text = job?.failure ? TEXT.retry : downloaded > 0 ? TEXT.resume : installed ? TEXT.update : TEXT.download;
      actions.append(button(`${id}:install`, text, () => invoke("install", { id })));
    }
    if (installed && !active) {
      actions.append(button(`${id}:use`, TEXT.use, () => invoke("menu", { id: `pack:${id}` })));
    }
    if (installed) actions.append(removeButton(id, entry.installed_size));
  }
  li.append(actions, credits(pack));
  return li;
}

// Asks once more before deleting gigabytes.
function removeButton(id, bytes) {
  const remove = button(`${id}:remove`, TEXT.remove, () => {
    if (remove.dataset.confirm) return invoke("remove", { id });
    remove.dataset.confirm = "yes";
    remove.textContent = TEXT.confirmRemove(size(bytes));
  });
  remove.onblur = () => {
    delete remove.dataset.confirm;
    remove.textContent = TEXT.remove;
  };
  return remove;
}

function bar() {
  const label = element("span");
  const meter = element("progress", { max: 1, value: 0 });
  const wrap = element("label", { className: "bar" }, label, meter);
  return { wrap, label, meter };
}

function credits(pack) {
  return element(
    "details",
    {},
    element("summary", { textContent: TEXT.credits }),
    element(
      "dl",
      {},
      ...pack.files.flatMap((f) => [
        element("dt", { textContent: TEXT.creditLine(f.purpose, f.licence) }),
        element("dd", { textContent: f.attribution }),
      ]),
    ),
  );
}

function progress(id, p) {
  const item = packs.get(id);
  if (!item?.overall) return;
  if (!p) {
    item.overall.label.textContent = TEXT.starting;
    return;
  }
  const files = item.entry.pack.files;
  item.overall.label.textContent = TEXT.overall(Math.floor((100 * p.all_done) / p.all_total));
  item.overall.meter.value = p.all_done / p.all_total;
  item.file.label.textContent = TEXT.file(p.file + 1, files.length, files[p.file].purpose, TEXT.stages[p.stage]);
  item.file.meter.value = p.total ? p.done / p.total : 0;

  const now = Date.now();
  item.samples.push([now, p.all_done]);
  while (now - item.samples[0][0] > RATE_WINDOW_MS) item.samples.shift();
  const [start, from] = item.samples[0];
  const rate = (p.all_done - from) / (now - start);
  item.eta.textContent = now - start > 2000 && rate > 0 ? TEXT.eta((p.all_total - p.all_done) / rate / 1000) : "";
}

fillText(TEXT);
listen("install", ({ payload: [id, p] }) => progress(id, p));
listen("languages", load);
listen("status", ({ payload }) => {
  status = payload;
  load();
});
invoke("status").then((s) => {
  status = s;
  load();
});
