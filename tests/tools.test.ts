import { describe, expect, it } from "vitest";
import { compile, evaluate, format } from "../src/tools/expression";
import { graphMarks, niceStep, verticalRange } from "../src/tools/graph";
import { splitQuestions, tidyMaths } from "../src/tools/tidy";
import { convert, UNITS } from "../src/tools/units";

describe("calculator", () => {
  it.each([
    ["2+3*4", 14],
    ["2^3^2", 512],
    ["-2^2", -4],
    ["2^-1", 0.5],
    ["(1+2)(3+4)", 21],
    ["2pi", 2 * Math.PI],
    ["√(16)+√9", 7],
    ["5!", 120],
    ["50%", 0.5],
    ["3² × 2", 18],
    ["12 ÷ 4 − 1", 2],
    ["8/2*4", 16],
    ["10-4-3", 3],
  ])("%s", (source, expected) => expect(evaluate(source)).toBeCloseTo(expected));

  it("uses degrees when asked", () => {
    expect(evaluate("sin(30)", true)).toBeCloseTo(0.5);
    expect(evaluate("asin(0.5)", true)).toBeCloseTo(30);
  });

  it.each(["", "2+", "2)", "alert(1)", "2 $ 3", "x+1"])("rejects %j", (source) => {
    expect(() => evaluate(source)).toThrow();
  });

  it("hides floating point noise", () => expect(format(evaluate("0.1+0.2"))).toBe("0.3"));

  it("compiles x", () => {
    expect(compile("x^2 - 4x + 1")(3)).toBeCloseTo(-2);
    expect(compile("2sin(x)")(Math.PI / 2)).toBeCloseTo(2);
  });
});

describe("graph", () => {
  it("picks round steps", () => {
    expect(niceStep(10, 8)).toBe(1);
    expect(niceStep(100, 8)).toBe(10);
  });

  it("keeps zero in view and trims asymptotes", () => {
    const [low, high] = verticalRange(Array.from({ length: 401 }, (_, i) => [i, 1 / (i - 200.0001)]));
    expect(low).toBeLessThan(0);
    expect(high).toBeLessThan(10);
  });

  it("breaks the curve at an asymptote", () => {
    let n = 0;
    const marks = graphMarks({ expression: "1/x", from: -5, to: 5 }, "r", 0, 0, "yellow", () => String(n++));
    const curves = marks.filter((mark) => mark.kind === "stroke" && mark.size === 5);
    expect(curves.length).toBe(2);
  });
});

describe("questions", () => {
  it("strips numbering without eating the question", () => {
    expect(splitQuestions("1. Solve x+1=2\n2) What is 3.5 + 1?\n\nQ3: Name it\n3.5 + 2 = ?\n12 + 4")).toEqual([
      "Solve x+1=2",
      "What is 3.5 + 1?",
      "Name it",
      "3.5 + 2 = ?",
      "12 + 4",
    ]);
  });

  it("tidies typed maths", () => {
    expect(tidyMaths("x^2 + y^-1 >= sqrt 9")).toBe("x² + y⁻¹ ≥ √9");
    expect(tidyMaths("2^(10)")).toBe("2¹⁰");
    expect(tidyMaths("x^(-2)")).toBe("x⁻²");
  });
});

describe("units", () => {
  const unit = (kind: string, name: string) => UNITS[kind].find((item) => item.name === name)!;
  it("converts temperature with offsets", () => {
    expect(convert(100, unit("Temperature", "°C"), unit("Temperature", "°F"))).toBeCloseTo(212);
    expect(convert(-40, unit("Temperature", "°F"), unit("Temperature", "°C"))).toBeCloseTo(-40);
  });
  it("converts speed", () => expect(convert(36, unit("Speed", "km/h"), unit("Speed", "m/s"))).toBeCloseTo(10));
});
