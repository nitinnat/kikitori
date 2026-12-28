const TEXT = {
  empty: "Lines appear here once they are spoken.",
};

// The app keeps the same number of lines.
const MAX_LINES = 200;

const list = document.getElementById("lines");
const empty = document.getElementById("empty");
const entries = new Map();

function add({ lang, spaced, line, tokens, translation, is_final }) {
  if (!is_final || tokens.length === 0) return;
  const atEnd = innerHeight + scrollY >= document.body.scrollHeight - 4;
  let li = entries.get(line);
  if (!li) {
    li = document.createElement("li");
    const script = document.createElement("div");
    script.className = "script";
    script.lang = lang;
    script.append(...words(tokens.map(ruby), spaced));
    const roman = document.createElement("div");
    roman.className = "roman";
    roman.textContent = tokens.flatMap((t) => t.roman ?? []).join(" ");
    const meaning = document.createElement("div");
    meaning.className = "translation";
    li.append(script, roman, meaning);
    list.append(li);
    entries.set(line, li);
    if (entries.size > MAX_LINES) {
      const [oldest] = entries.keys();
      entries.get(oldest).remove();
      entries.delete(oldest);
    }
  }
  if (translation) li.lastChild.textContent = translation;
  empty.hidden = true;
  if (atEnd) scrollTo(0, document.body.scrollHeight);
}

fillText(TEXT);
window.__TAURI__.core.invoke("history").then((lines) => {
  lines.forEach(add);
  window.__TAURI__.event.listen("caption", (event) => add(event.payload));
});
