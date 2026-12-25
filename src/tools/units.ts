export interface Unit {
  name: string;
  factor: number;
  offset?: number;
}

export const UNITS: Record<string, Unit[]> = {
  Length: [
    { name: "mm", factor: 0.001 },
    { name: "cm", factor: 0.01 },
    { name: "m", factor: 1 },
    { name: "km", factor: 1000 },
    { name: "inches", factor: 0.0254 },
    { name: "feet", factor: 0.3048 },
    { name: "yards", factor: 0.9144 },
    { name: "miles", factor: 1609.344 },
  ],
  Mass: [
    { name: "mg", factor: 0.000001 },
    { name: "g", factor: 0.001 },
    { name: "kg", factor: 1 },
    { name: "tonnes", factor: 1000 },
    { name: "ounces", factor: 0.028349523125 },
    { name: "pounds", factor: 0.45359237 },
  ],
  Temperature: [
    { name: "°C", factor: 1, offset: 273.15 },
    { name: "°F", factor: 5 / 9, offset: 459.67 },
    { name: "K", factor: 1, offset: 0 },
  ],
  Volume: [
    { name: "ml", factor: 0.001 },
    { name: "litres", factor: 1 },
    { name: "cm³", factor: 0.001 },
    { name: "m³", factor: 1000 },
    { name: "UK pints", factor: 0.56826125 },
    { name: "US cups", factor: 0.2365882365 },
  ],
  Speed: [
    { name: "m/s", factor: 1 },
    { name: "km/h", factor: 1 / 3.6 },
    { name: "mph", factor: 0.44704 },
  ],
  Time: [
    { name: "seconds", factor: 1 },
    { name: "minutes", factor: 60 },
    { name: "hours", factor: 3600 },
    { name: "days", factor: 86400 },
  ],
};

export function convert(value: number, from: Unit, to: Unit): number {
  return ((value + (from.offset ?? 0)) * from.factor) / to.factor - (to.offset ?? 0);
}
