const FUNCTIONS: Record<string, (x: number) => number> = {
  sin: Math.sin,
  cos: Math.cos,
  tan: Math.tan,
  asin: Math.asin,
  acos: Math.acos,
  atan: Math.atan,
  sqrt: Math.sqrt,
  cbrt: Math.cbrt,
  ln: Math.log,
  log: Math.log10,
  exp: Math.exp,
  abs: Math.abs,
};
const ANGLE_IN = new Set(["sin", "cos", "tan"]);
const ANGLE_OUT = new Set(["asin", "acos", "atan"]);
const CONSTANTS: Record<string, number> = { pi: Math.PI, e: Math.E };
const NAMES = [...Object.keys(FUNCTIONS), ...Object.keys(CONSTANTS), "x"].sort((a, b) => b.length - a.length);
const SUPERSCRIPTS = "⁰¹²³⁴⁵⁶⁷⁸⁹";

type Node = (x: number) => number;
type Token = { type: "number"; value: number } | { type: "name" | "symbol"; value: string };

export class ExpressionError extends Error {}

function tokenize(source: string): Token[] {
  const text = source
    .replace(/[⁰¹²³⁴⁵⁶⁷⁸⁹]+/g, (run) => `^${[...run].map((c) => SUPERSCRIPTS.indexOf(c)).join("")}`)
    .replace(/×|·/g, "*")
    .replace(/÷/g, "/")
    .replace(/−/g, "-")
    .replace(/π/g, "pi")
    .replace(/√/g, "sqrt")
    .toLowerCase();
  const tokens: Token[] = [];
  let i = 0;
  while (i < text.length) {
    const rest = text.slice(i);
    const space = /^\s+/.exec(rest);
    if (space) {
      i += space[0].length;
      continue;
    }
    const number = /^(\d+\.?\d*|\.\d+)/.exec(rest);
    if (number) {
      tokens.push({ type: "number", value: Number(number[0]) });
      i += number[0].length;
      continue;
    }
    const name = NAMES.find((candidate) => rest.startsWith(candidate));
    if (name) {
      tokens.push({ type: "name", value: name });
      i += name.length;
      continue;
    }
    if ("+-*/^()!%".includes(text[i])) {
      tokens.push({ type: "symbol", value: text[i] });
      i++;
      continue;
    }
    throw new ExpressionError(`"${text[i]}" isn't something I can calculate`);
  }
  return tokens;
}

function factorial(n: number): number {
  if (n < 0 || !Number.isInteger(n)) return NaN;
  if (n > 170) return Infinity;
  let out = 1;
  for (let i = 2; i <= n; i++) out *= i;
  return out;
}

export function compile(source: string, degrees = false): Node {
  const tokens = tokenize(source);
  let at = 0;
  const peek = (value: string) => tokens[at]?.type === "symbol" && tokens[at].value === value;
  const take = (value: string) => peek(value) && !!++at;

  function sum(): Node {
    let left = product();
    for (;;) {
      const a = left;
      if (take("+")) {
        const b = product();
        left = (x) => a(x) + b(x);
      } else if (take("-")) {
        const b = product();
        left = (x) => a(x) - b(x);
      } else return left;
    }
  }

  function product(): Node {
    let left = unary();
    for (;;) {
      const a = left;
      const next = tokens[at];
      if (take("*")) {
        const b = unary();
        left = (x) => a(x) * b(x);
      } else if (take("/")) {
        const b = unary();
        left = (x) => a(x) / b(x);
      } else if (next && (next.type !== "symbol" || next.value === "(")) {
        const b = power();
        left = (x) => a(x) * b(x);
      } else return left;
    }
  }

  function unary(): Node {
    if (take("-")) {
      const value = unary();
      return (x) => -value(x);
    }
    if (take("+")) return unary();
    return power();
  }

  function power(): Node {
    const base = postfix();
    if (!take("^")) return base;
    const exponent = unary();
    return (x) => base(x) ** exponent(x);
  }

  function postfix(): Node {
    let value = atom();
    for (;;) {
      const inner = value;
      if (take("!")) value = (x) => factorial(inner(x));
      else if (take("%")) value = (x) => inner(x) / 100;
      else return value;
    }
  }

  function atom(): Node {
    const token = tokens[at++];
    if (!token) throw new ExpressionError("That stops too early");
    if (token.type === "number") return () => token.value;
    if (token.type === "name") {
      if (token.value === "x") return (x) => x;
      if (token.value in CONSTANTS) return () => CONSTANTS[token.value];
      const fn = FUNCTIONS[token.value];
      const argument = peek("(") ? atom() : power();
      if (degrees && ANGLE_IN.has(token.value)) return (x) => fn((argument(x) * Math.PI) / 180);
      if (degrees && ANGLE_OUT.has(token.value)) return (x) => (fn(argument(x)) * 180) / Math.PI;
      return (x) => fn(argument(x));
    }
    if (token.value === "(") {
      const value = sum();
      if (!take(")") && at < tokens.length) throw new ExpressionError("A bracket doesn't match");
      return value;
    }
    throw new ExpressionError(`"${token.value}" is in an odd place`);
  }

  if (!tokens.length) throw new ExpressionError("Type something to work out");
  const root = sum();
  if (at < tokens.length) throw new ExpressionError(`"${tokens[at].value}" is in an odd place`);
  return root;
}

export function evaluate(source: string, degrees = false): number {
  if (tokenize(source).some((token) => token.value === "x")) {
    throw new ExpressionError("x has no value here. Use the graph for that");
  }
  return compile(source, degrees)(0);
}

export function format(value: number): string {
  if (Number.isNaN(value)) return "undefined";
  if (!Number.isFinite(value)) return value > 0 ? "∞" : "−∞";
  const rounded = Number(value.toPrecision(12));
  const text = Math.abs(rounded) < 1e-15 ? "0" : String(rounded);
  return text.replace("-", "−");
}
