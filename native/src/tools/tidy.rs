const UP: [char; 10] = ['⁰', '¹', '²', '³', '⁴', '⁵', '⁶', '⁷', '⁸', '⁹'];

fn power(rest: &str) -> Option<(String, usize)> {
    let mut at = 1;
    let bracket = rest[at..].starts_with('(');
    at += usize::from(bracket);
    let mut out = String::new();
    if rest[at..].starts_with('-') {
        out.push('⁻');
        at += 1;
    }
    let digits = rest[at..].bytes().take_while(u8::is_ascii_digit).count();
    if digits == 0 {
        return None;
    }
    out.extend(rest[at..at + digits].bytes().map(|b| UP[usize::from(b - b'0')]));
    at += digits;
    if bracket {
        if !rest[at..].starts_with(')') {
            return None;
        }
        at += 1;
    }
    Some((out, at))
}

pub fn tidy_maths(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(c) = rest.chars().next() {
        if c == '^' {
            if let Some((raised, used)) = power(rest) {
                out.push_str(&raised);
                rest = &rest[used..];
                continue;
            }
        }
        let word = |c: char| c.is_alphanumeric() || c == '_';
        if let Some(after) = rest.strip_prefix("sqrt") {
            if !out.ends_with(word) && !after.starts_with(word) {
                out.push('√');
                rest = after.trim_start();
                continue;
            }
        }
        let symbols = [("<=", '≤'), (">=", '≥'), ("!=", '≠'), ("+-", '±')];
        if let Some((from, to)) = symbols.iter().find(|(from, _)| rest.starts_with(from)) {
            out.push(*to);
            rest = &rest[from.len()..];
            continue;
        }
        out.push(c);
        rest = &rest[c.len_utf8()..];
    }
    out
}

fn without_number(line: &str) -> &str {
    let line = line.trim();
    let mut rest = line;
    for prefix in ["question", "q"] {
        if rest.get(..prefix.len()).is_some_and(|start| start.eq_ignore_ascii_case(prefix)) {
            rest = rest[prefix.len()..].trim_start();
            break;
        }
    }
    rest = rest.strip_prefix('(').unwrap_or(rest);
    let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
    if !(1..=3).contains(&digits) {
        return line;
    }
    let mut after = rest[digits..].chars();
    let stop = after.next();
    let next = after.next();
    let spaced = matches!(stop, Some('.' | ')' | ':')) && next.is_some_and(char::is_whitespace);
    let tight = matches!(stop, Some('.' | ')')) && next.is_some_and(|c| !c.is_ascii_digit() && !c.is_whitespace());
    if spaced || tight { rest[digits + 1..].trim_start() } else { line }
}

pub fn split_questions(text: &str) -> Vec<String> {
    text.lines().map(|line| tidy_maths(without_number(line))).filter(|line| !line.is_empty()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_numbering_without_eating_the_question() {
        assert_eq!(
            split_questions(
                "1. Solve x+1=2\n2) What is 3.5 + 1?\n\nQ3: Name it\n3.5 + 2 = ?\n12 + 4\n(4) Go\nQuick one"
            ),
            ["Solve x+1=2", "What is 3.5 + 1?", "Name it", "3.5 + 2 = ?", "12 + 4", "Go", "Quick one"]
        );
    }

    #[test]
    fn tidies_typed_maths() {
        assert_eq!(tidy_maths("x^2 + y^-1 >= sqrt 9"), "x² + y⁻¹ ≥ √9");
        assert_eq!(tidy_maths("2^(10) x^(-2) a^n é^2"), "2¹⁰ x⁻² a^n é²");
        assert_eq!(tidy_maths("x^(2+1)"), "x^(2+1)");
    }
}
