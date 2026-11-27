// Start page pictures drawn by RUSTERA itself, so nothing is downloaded.
(() => {
const W = 1600, H = 900;
// The same seed always gives the same picture.
const random = (seed) => () => (seed = (seed * 48271) % 2147483647) / 2147483647;
const rect = (x, y, w, h, fill, extra = "") => `<rect x="${x}" y="${y}" width="${w}" height="${h}" fill="${fill}" ${extra}/>`;
const circle = (x, y, r, fill, extra = "") => `<circle cx="${x}" cy="${y}" r="${r}" fill="${fill}" ${extra}/>`;
const path = (d, fill, extra = "") => `<path d="${d}" fill="${fill}" ${extra}/>`;
const gradient = (id, ...colors) => `<linearGradient id="${id}" x1="0" y1="0" x2="0" y2="1">` +
  colors.map((c, i) => `<stop offset="${i / (colors.length - 1)}" stop-color="${c}"/>`).join("") + "</linearGradient>";
const stars = (rnd, count, bottom) => Array.from({ length: count }, () =>
  circle((rnd() * W) | 0, (rnd() * bottom) | 0, (rnd() * 1.6 + 0.4).toFixed(1), "#fff", `opacity="${(rnd() * 0.7 + 0.2).toFixed(2)}"`)).join("");
// A jagged line from the left edge to the right one, closed along the bottom.
function ridge(rnd, base, height, step, fill) {
  let d = `M0 ${H}L0 ${base}`;
  for (let x = step; x < W + step; x += step) d += `L${x - step / 2} ${(base - rnd() * height) | 0}L${x} ${(base - rnd() * height * 0.4) | 0}`;
  return path(d + `L${W} ${H}Z`, fill);
}
const svg = (defs, body) => `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${W} ${H}" preserveAspectRatio="xMidYMid slice"><defs>${defs}</defs>${body}</svg>`;

const scenes = {
  mountains() {
    const rnd = random(7);
    return svg(gradient("s", "#1b1f4b", "#7a3f72", "#f29a6b"),
      rect(0, 0, W, H, "url(#s)") + stars(rnd, 90, 330) + circle(1130, 500, 90, "#ffd9a0") +
      ridge(rnd, 640, 260, 260, "#6b3f6e") + ridge(rnd, 740, 200, 200, "#432c56") + ridge(rnd, 850, 140, 140, "#1d1733"));
  },
  north() {
    const rnd = random(21);
    const ribbon = (y, color, opacity, width) => path(`M-50 ${y}C300 ${y - 220} 550 ${y + 130} 880 ${y - 60}S1400 ${y - 190} 1660 ${y - 80}`,
      "none", `stroke="${color}" stroke-width="${width}" opacity="${opacity}" filter="url(#b)"`);
    return svg(gradient("s", "#020714", "#0a2038", "#123a4a") + '<filter id="b" x="-20%" y="-100%" width="140%" height="300%"><feGaussianBlur stdDeviation="28"/></filter>',
      rect(0, 0, W, H, "url(#s)") + stars(rnd, 170, 620) + ribbon(360, "#35e8a0", 0.65, 90) + ribbon(290, "#3bc4d8", 0.45, 60) + ribbon(230, "#9a6bf0", 0.35, 45) +
      ridge(rnd, 760, 150, 320, "#0b1c2a") + ridge(rnd, 860, 70, 50, "#040c13"));
  },
  space() {
    const rnd = random(99);
    return svg(gradient("p", "#f0a36b", "#8a3f86") + '<radialGradient id="n"><stop offset="0" stop-color="#5b3aa8" stop-opacity=".7"/><stop offset="1" stop-color="#5b3aa8" stop-opacity="0"/></radialGradient>',
      rect(0, 0, W, H, "#070817") + circle(380, 300, 520, "url(#n)") + stars(rnd, 320, H) + circle(1220, 640, 170, "url(#p)") +
      '<ellipse cx="1220" cy="640" rx="290" ry="58" fill="none" stroke="#e9d3ff" stroke-width="9" opacity=".55" transform="rotate(-18 1220 640)"/>' + circle(300, 190, 34, "#c8d4ff"));
  },
  city() {
    const rnd = random(5);
    let towers = "";
    for (let x = 0; x < W; ) {
      const width = 70 + ((rnd() * 90) | 0), top = 430 + ((rnd() * 300) | 0);
      towers += rect(x, top, width, H - top, "#0d0f22");
      for (let wx = x + 12; wx < x + width - 14; wx += 22)
        for (let wy = top + 16; wy < H - 20; wy += 28) if (rnd() > 0.68) towers += rect(wx, wy, 8, 12, "#ffcf6e", 'opacity=".8"');
      x += width + 6;
    }
    return svg(gradient("s", "#0b1030", "#2d2a63", "#b4597a"), rect(0, 0, W, H, "url(#s)") + stars(rnd, 100, 330) + circle(260, 190, 55, "#f4efd8") + towers);
  },
  waves() {
    const layer = (y, fill) => path(`M0 ${y}Q200 ${y - 80} 400 ${y}T800 ${y}T1200 ${y}T1600 ${y}V${H}H0Z`, fill);
    return svg(gradient("s", "#10234f", "#2f6f9f", "#f2c38b"),
      rect(0, 0, W, H, "url(#s)") + circle(800, 470, 110, "#ffe2b0") +
      layer(560, "#2a7893") + layer(650, "#1c5d7c") + layer(740, "#124460") + layer(830, "#0a2c43"));
  },
};

const NAMES = {
  aurora: ["Аврора", "Aurora"], sunset: ["Закат", "Sunset"], ocean: ["Океан", "Ocean"], forest: ["Лес", "Forest"],
  graphite: ["Графит", "Graphite"], mountains: ["Горы", "Mountains"], north: ["Северное сияние", "Northern lights"],
  space: ["Космос", "Space"], city: ["Ночной город", "Night city"], waves: ["Волны", "Waves"],
  daily: ["Новый каждый день", "A new one daily"], image: ["Своя картинка", "Own image"],
};
const cache = {};
const url = (id) => cache[id] || (cache[id] = "data:image/svg+xml;charset=utf-8," + encodeURIComponent(scenes[id]()));
// Counted in local days, so the picture changes at local midnight.
const today = () => { const now = new Date(); return Math.floor((now - now.getTimezoneOffset() * 60000) / 86400000); };
const rotation = Object.keys(NAMES).filter((id) => id !== "daily" && id !== "image");

function paint(node, background, own) {
  if (background === "image" && own) { node.style.backgroundImage = `url("${own}")`; return; }
  let id = background === "daily" ? rotation[today() % rotation.length] : background;
  if (!NAMES[id] || id === "image") id = "aurora";
  if (scenes[id]) node.style.backgroundImage = `url("${url(id)}")`;
  else node.classList.add("bg-" + id);
}

// Large photos are scaled down so that any ordinary picture can be used.
async function prepare(file) {
  if (file.size > 40 * 1024 * 1024) throw new Error("large");
  const image = new Image();
  image.src = await new Promise((done, fail) => {
    const reader = new FileReader();
    reader.onload = () => done(reader.result);
    reader.onerror = fail;
    reader.readAsDataURL(file);
  });
  await image.decode();
  for (let side = 2560, quality = 0.9; side > 300; side *= 0.8, quality -= 0.05) {
    const scale = Math.min(1, side / Math.max(image.naturalWidth, image.naturalHeight));
    const canvas = document.createElement("canvas");
    canvas.width = Math.max(1, Math.round(image.naturalWidth * scale));
    canvas.height = Math.max(1, Math.round(image.naturalHeight * scale));
    const context = canvas.getContext("2d");
    // JPEG has no transparency.
    context.fillStyle = "#101426";
    context.fillRect(0, 0, canvas.width, canvas.height);
    context.drawImage(image, 0, 0, canvas.width, canvas.height);
    const data = canvas.toDataURL("image/jpeg", quality);
    if (data.length < 3900000) return data;
  }
  throw new Error("large");
}

window.home = {
  paint, prepare,
  ids: Object.keys(NAMES),
  name: (id, lang) => NAMES[id][lang === "en" ? 1 : 0],
  greeting(lang, hour) {
    const part = hour < 5 ? 0 : hour < 12 ? 1 : hour < 18 ? 2 : 3;
    return (lang === "en" ? ["Good night", "Good morning", "Good afternoon", "Good evening"]
      : ["Доброй ночи", "Доброе утро", "Добрый день", "Добрый вечер"])[part];
  },
};
})();
