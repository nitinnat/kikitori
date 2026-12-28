// A token as written, with its reading above it when it has one.
function ruby({ surface, reading }) {
  const ruby = document.createElement("ruby");
  ruby.append(surface);
  if (reading) {
    const rt = document.createElement("rt");
    rt.textContent = reading;
    ruby.append(rt);
  }
  return ruby;
}

// The tokens' elements, with a space between each two if the script is written that way.
function words(elements, spaced) {
  return spaced ? elements.flatMap((e, i) => (i ? [" ", e] : [e])) : elements;
}

// Fills every element that has a data-text attribute with that entry of `text`.
function fillText(text) {
  for (const element of document.querySelectorAll("[data-text]")) {
    element.textContent = text[element.dataset.text];
  }
}
