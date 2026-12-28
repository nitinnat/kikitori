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
