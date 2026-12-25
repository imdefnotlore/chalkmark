const UP = "⁰¹²³⁴⁵⁶⁷⁸⁹";

export function tidyMaths(text: string): string {
  return text
    .replace(/\^\(?(-?\d+)\)?/g, (_, digits: string) =>
      [...digits].map((c) => (c === "-" ? "⁻" : UP[Number(c)])).join(""),
    )
    .replace(/\bsqrt\b\s*/g, "√")
    .replace(/<=/g, "≤")
    .replace(/>=/g, "≥")
    .replace(/!=/g, "≠")
    .replace(/\+-/g, "±");
}

export function splitQuestions(text: string): string[] {
  return text
    .split("\n")
    .map((line) => tidyMaths(line.replace(/^\s*(?:q(?:uestion)?\s*)?\(?\d{1,3}(?:[.):]\s+|[.)](?=[^\d\s]))/i, "").trim()))
    .filter(Boolean);
}
