// A finished line stays up this long unless the next one replaces it.
const LINGER_MS = 4000;

const caption = document.getElementById("caption");
const text = document.getElementById("text");
const roman = document.getElementById("roman");
const translation = document.getElementById("translation");
let hide;

function render({ lang, tokens, translation: meaning, is_final }) {
  clearTimeout(hide);
  text.lang = lang;
  text.replaceChildren();
  roman.replaceChildren();
  for (const { surface, reading, roman: r } of tokens) {
    const ruby = document.createElement("ruby");
    ruby.append(surface);
    if (reading) {
      const rt = document.createElement("rt");
      rt.textContent = reading;
      ruby.append(rt);
    }
    text.append(ruby);
    if (r) {
      const span = document.createElement("span");
      span.textContent = r;
      roman.append(span);
    }
  }
  translation.textContent = meaning ?? "";
  caption.hidden = tokens.length === 0;
  if (is_final) hide = setTimeout(() => (caption.hidden = true), LINGER_MS);
}

window.__TAURI__.event.listen("caption", (event) => render(event.payload));
