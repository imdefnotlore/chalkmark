export type SceneName = "ridges" | "night" | "slate";

export const SCENES: [SceneName, string][] = [
  ["ridges", "Ridges"],
  ["night", "Night sky"],
  ["slate", "Slate"],
];

function seeded(seed: number) {
  let state = seed;
  return () => {
    state = (state * 1664525 + 1013904223) >>> 0;
    return state / 4294967296;
  };
}

function ridge(seed: number, rough: number) {
  const random = seeded(seed);
  const waves = Array.from({ length: 9 }, (_, i) => ({
    rate: 1.4 * 1.75 ** i * (0.8 + random() * 0.4),
    phase: random() * Math.PI * 2,
    height: rough ** i,
  }));
  const total = waves.reduce((sum, wave) => sum + wave.height, 0);
  return (t: number) =>
    waves.reduce((sum, wave) => sum + (1 - Math.abs(Math.sin(t * wave.rate + wave.phase))) * wave.height, 0) / total;
}

function cloud(width: number, height: number, seed: number): HTMLCanvasElement {
  const random = seeded(seed);
  const out = document.createElement("canvas");
  out.width = width;
  out.height = height;
  const ctx = out.getContext("2d")!;
  ctx.imageSmoothingQuality = "high";
  for (let cells = 4, alpha = 0.5; cells <= 128; cells *= 2, alpha *= 0.62) {
    const small = document.createElement("canvas");
    small.width = cells;
    small.height = Math.max(2, Math.round((cells * height) / width));
    const layer = small.getContext("2d")!;
    const image = layer.createImageData(small.width, small.height);
    for (let i = 0; i < image.data.length; i += 4) {
      image.data[i] = image.data[i + 1] = image.data[i + 2] = 255;
      image.data[i + 3] = random() * 255;
    }
    layer.putImageData(image, 0, 0);
    ctx.globalAlpha = alpha;
    ctx.drawImage(small, 0, 0, width, height);
  }
  return out;
}

function paintRidges(ctx: CanvasRenderingContext2D, w: number, h: number) {
  const sky = ctx.createLinearGradient(0, 0, 0, h * 0.75);
  sky.addColorStop(0, "#26375c");
  sky.addColorStop(0.45, "#6a6c93");
  sky.addColorStop(0.78, "#c99a9d");
  sky.addColorStop(1, "#f0c6a4");
  ctx.fillStyle = sky;
  ctx.fillRect(0, 0, w, h);
  ctx.save();
  ctx.globalAlpha = 0.13;
  ctx.globalCompositeOperation = "soft-light";
  ctx.drawImage(cloud(w, h, 11), 0, 0);
  ctx.restore();
  const layers = 7;
  const far = [186, 146, 158];
  const near = [17, 25, 42];
  for (let i = 0; i < layers; i++) {
    const t = i / (layers - 1);
    const shape = ridge(40 + i * 17, 0.54 + t * 0.06);
    const base = h * (0.5 + t * 0.4);
    const rise = h * (0.13 + t * 0.13);
    const ease = t ** 0.8;
    const color = far.map((value, k) => Math.round(value + (near[k] - value) * ease));
    ctx.beginPath();
    ctx.moveTo(0, h);
    for (let x = 0; x <= w; x += 2) ctx.lineTo(x, base - (shape((x / w) * (2.2 + t) + i) - 0.45) * rise * 2);
    ctx.lineTo(w, h);
    ctx.closePath();
    const fill = ctx.createLinearGradient(0, base - rise, 0, base + h * 0.2);
    fill.addColorStop(0, `rgb(${color.join(" ")})`);
    fill.addColorStop(1, `rgb(${color.map((v, k) => Math.round(v + (far[k] - v) * 0.36 * (1 - t))).join(" ")})`);
    ctx.fillStyle = fill;
    ctx.fill();
  }
}

function paintNight(ctx: CanvasRenderingContext2D, w: number, h: number) {
  const sky = ctx.createLinearGradient(0, 0, w * 0.25, h);
  sky.addColorStop(0, "#070b1c");
  sky.addColorStop(0.6, "#122046");
  sky.addColorStop(1, "#2c4a72");
  ctx.fillStyle = sky;
  ctx.fillRect(0, 0, w, h);
  const band = document.createElement("canvas");
  band.width = w;
  band.height = h;
  const layer = band.getContext("2d")!;
  layer.translate(w / 2, h / 2);
  layer.rotate(-0.55);
  layer.scale(1, 0.24);
  const glow = layer.createRadialGradient(0, 0, 0, 0, 0, w * 0.75);
  glow.addColorStop(0, "rgb(170 176 226 / 0.55)");
  glow.addColorStop(0.5, "rgb(112 128 200 / 0.24)");
  glow.addColorStop(1, "rgb(80 100 180 / 0)");
  layer.fillStyle = glow;
  layer.fillRect(-w, -h * 3, w * 2, h * 6);
  layer.setTransform(1, 0, 0, 1, 0, 0);
  layer.globalCompositeOperation = "destination-in";
  layer.drawImage(cloud(w, h, 5), 0, 0);
  ctx.drawImage(band, 0, 0);
  const random = seeded(99);
  for (let i = 0; i < 1500; i++) {
    const x = random() * w;
    const y = random() * h;
    const bright = random() ** 7;
    ctx.globalAlpha = 0.22 + bright * 0.78;
    ctx.fillStyle = random() > 0.8 ? "#ffe3c4" : "#e3ebff";
    ctx.beginPath();
    ctx.arc(x, y, (0.35 + bright * 1.5) * (w / 1920), 0, Math.PI * 2);
    ctx.fill();
  }
  ctx.globalAlpha = 1;
  const shape = ridge(7, 0.55);
  ctx.beginPath();
  ctx.moveTo(0, h);
  for (let x = 0; x <= w; x += 2) ctx.lineTo(x, h * 0.95 - shape((x / w) * 2.4) * h * 0.13);
  ctx.lineTo(w, h);
  ctx.fillStyle = "#050914";
  ctx.fill();
}

function paintSlate(ctx: CanvasRenderingContext2D, w: number, h: number) {
  ctx.fillStyle = "#2b3533";
  ctx.fillRect(0, 0, w, h);
  ctx.globalAlpha = 0.13;
  ctx.drawImage(cloud(w, h, 23), 0, 0);
  const random = seeded(3);
  ctx.lineCap = "round";
  ctx.strokeStyle = "#dfe9e4";
  ctx.filter = "blur(18px)";
  for (let i = 0; i < 46; i++) {
    ctx.globalAlpha = 0.012 + random() * 0.028;
    ctx.lineWidth = 40 + random() * 70;
    const x = random() * w;
    const y = random() * h;
    const reach = 160 + random() * 420;
    ctx.beginPath();
    ctx.moveTo(x, y);
    ctx.quadraticCurveTo(x + reach / 2, y - 50 + random() * 100, x + reach, y - 60 + random() * 120);
    ctx.stroke();
  }
  ctx.filter = "none";
  ctx.globalAlpha = 1;
}

const PAINTERS = { ridges: paintRidges, night: paintNight, slate: paintSlate };

export function paintScene(name: SceneName, width = 1920, height = 1200): HTMLCanvasElement {
  const canvas = document.createElement("canvas");
  canvas.width = width;
  canvas.height = height;
  PAINTERS[name](canvas.getContext("2d")!, width, height);
  return canvas;
}
