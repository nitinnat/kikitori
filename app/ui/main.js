const sample = {
  lang: "ja",
  tokens: [
    { surface: "今日", reading: "きょう", roman: "kyō" },
    { surface: "は", roman: "wa" },
    { surface: "いい", roman: "ii" },
    { surface: "天気", reading: "てんき", roman: "tenki" },
    { surface: "です", roman: "desu" },
    { surface: "ね", roman: "ne" },
  ],
};

function render({ lang, tokens }) {
  const text = document.getElementById("text");
  const roman = document.getElementById("roman");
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
}

render(sample);
