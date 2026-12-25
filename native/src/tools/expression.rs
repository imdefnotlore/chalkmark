use std::f64::consts::{E, PI};

const UP: &str = "⁰¹²³⁴⁵⁶⁷⁸⁹";
const NAMES: [&str; 15] =
    ["asin", "acos", "atan", "sqrt", "cbrt", "sin", "cos", "tan", "log", "exp", "abs", "ln", "pi", "e", "x"];

#[derive(Clone, Debug, PartialEq)]
enum Token {
    Number(f64),
    Name(&'static str),
    Symbol(char),
}

#[derive(Debug)]
pub enum Node {
    Number(f64),
    X,
    Negate(Box<Node>),
    Factorial(Box<Node>),
    Percent(Box<Node>),
    Pair(char, Box<Node>, Box<Node>),
    Call(&'static str, Box<Node>, bool),
}

fn tokenize(source: &str) -> Result<Vec<Token>, String> {
    let mut text = String::new();
    let mut raised = false;
    for c in source.chars() {
        let digit = UP.chars().position(|up| up == c);
        if let Some(digit) = digit {
            if !raised {
                text.push('^');
            }
            text.push((b'0' + digit as u8) as char);
        } else {
            match c {
                '×' | '·' => text.push('*'),
                '÷' => text.push('/'),
                '−' => text.push('-'),
                'π' => text.push_str("pi"),
                '√' => text.push_str("sqrt"),
                _ => text.extend(c.to_lowercase()),
            }
        }
        raised = digit.is_some();
    }
    let mut rest = text.as_str();
    let mut tokens = Vec::new();
    while let Some(c) = rest.chars().next() {
        if c.is_whitespace() {
            rest = rest.trim_start();
        } else if c.is_ascii_digit() || c == '.' {
            let mut dots = 0;
            let end = rest
                .find(|c: char| {
                    dots += usize::from(c == '.');
                    !(c.is_ascii_digit() || (c == '.' && dots == 1))
                })
                .unwrap_or(rest.len());
            tokens.push(Token::Number(rest[..end].parse().map_err(|_| "\".\" is in an odd place".to_owned())?));
            rest = &rest[end..];
        } else if let Some(name) = NAMES.iter().find(|name| rest.starts_with(**name)) {
            tokens.push(Token::Name(name));
            rest = &rest[name.len()..];
        } else if "+-*/^()!%".contains(c) {
            tokens.push(Token::Symbol(c));
            rest = &rest[c.len_utf8()..];
        } else {
            return Err(format!("\"{c}\" isn't something I can calculate"));
        }
    }
    Ok(tokens)
}

struct Parser {
    tokens: Vec<Token>,
    at: usize,
    degrees: bool,
    depth: usize,
}

type Parsed = Result<Node, String>;

fn pair(symbol: char, a: Node, b: Node) -> Node {
    Node::Pair(symbol, Box::new(a), Box::new(b))
}

impl Parser {
    fn peek(&self, symbol: char) -> bool {
        self.tokens.get(self.at) == Some(&Token::Symbol(symbol))
    }

    fn take(&mut self, symbol: char) -> bool {
        let found = self.peek(symbol);
        self.at += usize::from(found);
        found
    }

    fn odd(&self, at: usize) -> String {
        let text = match &self.tokens[at] {
            Token::Number(value) => value.to_string(),
            Token::Name(name) => (*name).to_owned(),
            Token::Symbol(symbol) => symbol.to_string(),
        };
        format!("\"{text}\" is in an odd place")
    }

    fn sum(&mut self) -> Parsed {
        let mut left = self.product()?;
        loop {
            let symbol = if self.take('+') {
                '+'
            } else if self.take('-') {
                '-'
            } else {
                return Ok(left);
            };
            left = pair(symbol, left, self.product()?);
        }
    }

    fn product(&mut self) -> Parsed {
        let mut left = self.unary()?;
        loop {
            left = if self.take('*') {
                pair('*', left, self.unary()?)
            } else if self.take('/') {
                pair('/', left, self.unary()?)
            } else if matches!(self.tokens.get(self.at), Some(Token::Number(_) | Token::Name(_) | Token::Symbol('('))) {
                pair('*', left, self.power()?)
            } else {
                return Ok(left);
            };
        }
    }

    fn unary(&mut self) -> Parsed {
        self.depth += 1;
        if self.depth > 200 {
            return Err("That's too long to work out".into());
        }
        let value = if self.take('-') {
            self.unary().map(|value| Node::Negate(Box::new(value)))
        } else if self.take('+') {
            self.unary()
        } else {
            self.power()
        };
        self.depth -= 1;
        value
    }

    fn power(&mut self) -> Parsed {
        let base = self.postfix()?;
        if self.take('^') { Ok(pair('^', base, self.unary()?)) } else { Ok(base) }
    }

    fn postfix(&mut self) -> Parsed {
        let mut value = self.atom()?;
        loop {
            value = if self.take('!') {
                Node::Factorial(Box::new(value))
            } else if self.take('%') {
                Node::Percent(Box::new(value))
            } else {
                return Ok(value);
            };
        }
    }

    fn atom(&mut self) -> Parsed {
        let Some(token) = self.tokens.get(self.at).cloned() else {
            return Err("That stops too early".into());
        };
        self.at += 1;
        match token {
            Token::Number(value) => Ok(Node::Number(value)),
            Token::Name("x") => Ok(Node::X),
            Token::Name("pi") => Ok(Node::Number(PI)),
            Token::Name("e") => Ok(Node::Number(E)),
            Token::Name(name) => {
                self.depth += 1;
                if self.depth > 200 {
                    return Err("That's too long to work out".into());
                }
                let argument = if self.peek('(') { self.atom()? } else { self.power()? };
                self.depth -= 1;
                Ok(Node::Call(name, Box::new(argument), self.degrees))
            }
            Token::Symbol('(') => {
                let value = self.sum()?;
                if !self.take(')') && self.at < self.tokens.len() {
                    return Err("A bracket doesn't match".into());
                }
                Ok(value)
            }
            Token::Symbol(_) => Err(self.odd(self.at - 1)),
        }
    }
}

fn factorial(n: f64) -> f64 {
    if n < 0.0 || n.fract() != 0.0 {
        f64::NAN
    } else if n > 170.0 {
        f64::INFINITY
    } else {
        (2..=n as u32).map(f64::from).product()
    }
}

impl Node {
    pub fn at(&self, x: f64) -> f64 {
        match self {
            Node::Number(value) => *value,
            Node::X => x,
            Node::Negate(value) => -value.at(x),
            Node::Factorial(value) => factorial(value.at(x)),
            Node::Percent(value) => value.at(x) / 100.0,
            Node::Pair(symbol, a, b) => {
                let (a, b) = (a.at(x), b.at(x));
                match symbol {
                    '+' => a + b,
                    '-' => a - b,
                    '*' => a * b,
                    '/' => a / b,
                    _ => a.powf(b),
                }
            }
            Node::Call(name, value, degrees) => {
                let v = value.at(x);
                let angle = if *degrees { v.to_radians() } else { v };
                let out = |a: f64| if *degrees { a.to_degrees() } else { a };
                match *name {
                    "sin" => angle.sin(),
                    "cos" => angle.cos(),
                    "tan" => angle.tan(),
                    "asin" => out(v.asin()),
                    "acos" => out(v.acos()),
                    "atan" => out(v.atan()),
                    "sqrt" => v.sqrt(),
                    "cbrt" => v.cbrt(),
                    "ln" => v.ln(),
                    "log" => v.log10(),
                    "exp" => v.exp(),
                    _ => v.abs(),
                }
            }
        }
    }
}

pub fn compile(source: &str, degrees: bool) -> Parsed {
    let tokens = tokenize(source)?;
    if tokens.is_empty() {
        return Err("Type something to work out".into());
    }
    let mut parser = Parser { tokens, at: 0, degrees, depth: 0 };
    let root = parser.sum()?;
    if parser.at < parser.tokens.len() { Err(parser.odd(parser.at)) } else { Ok(root) }
}

pub fn evaluate(source: &str, degrees: bool) -> Result<f64, String> {
    if tokenize(source)?.contains(&Token::Name("x")) {
        return Err("x has no value here. Use the graph for that".into());
    }
    Ok(compile(source, degrees)?.at(0.0))
}

pub fn format(value: f64) -> String {
    if value.is_nan() {
        return "undefined".into();
    }
    if value.is_infinite() {
        return if value > 0.0 { "∞" } else { "−∞" }.into();
    }
    let rounded: f64 = format!("{value:.11e}").parse().unwrap_or(value);
    if rounded.abs() < 1e-15 {
        return "0".into();
    }
    let text = if (1e-6..1e15).contains(&rounded.abs()) {
        rounded.to_string()
    } else {
        let text = format!("{rounded:e}");
        let (digits, power) = text.split_once('e').unwrap_or((&text, "0"));
        let raised: String =
            power.chars().map(|c| c.to_digit(10).and_then(|d| UP.chars().nth(d as usize)).unwrap_or('⁻')).collect();
        format!("{digits} × 10{raised}")
    };
    text.replace('-', "−")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn calculates() {
        for (source, expected) in [
            ("2+3*4", 14.0),
            ("2^3^2", 512.0),
            ("-2^2", -4.0),
            ("2^-1", 0.5),
            ("(1+2)(3+4)", 21.0),
            ("2pi", 2.0 * PI),
            ("√(16)+√9", 7.0),
            ("5!", 120.0),
            ("50%", 0.5),
            ("3² × 2", 18.0),
            ("12 ÷ 4 − 1", 2.0),
            ("8/2*4", 16.0),
            ("10-4-3", 3.0),
        ] {
            let got = evaluate(source, false).unwrap();
            assert!((got - expected).abs() < 1e-9, "{source} gave {got}");
        }
        assert!((evaluate("sin(30)", true).unwrap() - 0.5).abs() < 1e-9);
        assert!((evaluate("asin(0.5)", true).unwrap() - 30.0).abs() < 1e-9);
        assert!((compile("x^2 - 4x + 1", false).unwrap().at(3.0) + 2.0).abs() < 1e-9);
        assert!((compile("2sin(x)", false).unwrap().at(PI / 2.0) - 2.0).abs() < 1e-9);
    }

    #[test]
    fn rejects_nonsense_without_crashing() {
        let deep = "(".repeat(100_000);
        let roots = "sqrt".repeat(50_000);
        for source in ["", "2+", "2)", "alert(1)", "2 $ 3", "x+1", ".", "1.2.3.", &deep, &roots] {
            assert!(evaluate(source, false).is_err() || source == "1.2.3.");
        }
    }

    #[test]
    fn formats() {
        assert_eq!(format(0.1 + 0.2), "0.3");
        assert_eq!(format(-2.5), "−2.5");
        assert_eq!(format(3e20), "3 × 10²⁰");
        assert_eq!(format(2e-9), "2 × 10⁻⁹");
        assert_eq!(format(f64::NAN), "undefined");
    }
}
