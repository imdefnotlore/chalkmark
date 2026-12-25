export interface Tint {
  hue: number;
  chroma: number;
  light: number;
}

const linear = (value: number) => {
  const v = value / 255;
  return v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4;
};

export function toOklab(r: number, g: number, b: number): [number, number, number] {
  const [lr, lg, lb] = [linear(r), linear(g), linear(b)];
  const l = Math.cbrt(0.4122214708 * lr + 0.5363325363 * lg + 0.0514459929 * lb);
  const m = Math.cbrt(0.2119034982 * lr + 0.6806995451 * lg + 0.1073969566 * lb);
  const s = Math.cbrt(0.0883024619 * lr + 0.2817188376 * lg + 0.6299787005 * lb);
  return [
    0.2104542553 * l + 0.793617785 * m - 0.0040720468 * s,
    1.9779984951 * l - 2.428592205 * m + 0.4505937099 * s,
    0.0259040371 * l + 0.7827717662 * m - 0.8086757660 * s,
  ];
}

export function tintOf(pixels: Uint8ClampedArray): Tint {
  const bins = Array.from({ length: 24 }, () => ({ weight: 0, a: 0, b: 0 }));
  let light = 0;
  let count = 0;
  for (let i = 0; i < pixels.length; i += 4) {
    if (pixels[i + 3] < 128) continue;
    const [l, a, b] = toOklab(pixels[i], pixels[i + 1], pixels[i + 2]);
    light += l;
    count++;
    const chroma = Math.hypot(a, b);
    if (chroma < 0.015) continue;
    const angle = (Math.atan2(b, a) + Math.PI * 2) % (Math.PI * 2);
    const bin = bins[Math.floor((angle / (Math.PI * 2)) * 24) % 24];
    bin.weight += chroma;
    bin.a += a * chroma;
    bin.b += b * chroma;
  }
  const best = bins.reduce((top, bin) => (bin.weight > top.weight ? bin : top));
  if (!count) return { hue: 180, chroma: 0, light: 0.3 };
  if (!best.weight) return { hue: 180, chroma: 0, light: light / count };
  const [a, b] = [best.a / best.weight, best.b / best.weight];
  return {
    hue: Math.round(((Math.atan2(b, a) * 180) / Math.PI + 360) % 360),
    chroma: Math.hypot(a, b),
    light: light / count,
  };
}

export const darkenFor = (light: number) => Math.round(Math.min(60, Math.max(0, (light - 0.24) * 120)) / 5) * 5;
