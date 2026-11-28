//! Spoken English numbers to digits ("five point five" -> "5.5", "twenty-five
//! percent" -> "25%"). Rule-based, so it costs no model call at key-up.
//!
//! Conservative on purpose: a run of number words becomes digits only when the
//! whole run reads as one number, and a lone one to nine stays a word ("this
//! one", "three days") unless a decimal or "percent" makes it a figure.

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Unit,
    Teen,
    Ten,
    Hundred,
    Scale,
    And,
}

fn word_value(word: &str) -> Option<(Kind, u64)> {
    const UNITS: [&str; 10] = [
        "zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine",
    ];
    const TEENS: [&str; 10] = [
        "ten",
        "eleven",
        "twelve",
        "thirteen",
        "fourteen",
        "fifteen",
        "sixteen",
        "seventeen",
        "eighteen",
        "nineteen",
    ];
    const TENS: [&str; 8] = [
        "twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety",
    ];
    if let Some(i) = UNITS.iter().position(|w| *w == word) {
        return Some((Kind::Unit, i as u64));
    }
    if let Some(i) = TEENS.iter().position(|w| *w == word) {
        return Some((Kind::Teen, 10 + i as u64));
    }
    if let Some(i) = TENS.iter().position(|w| *w == word) {
        return Some((Kind::Ten, 20 + 10 * i as u64));
    }
    match word {
        "hundred" => Some((Kind::Hundred, 100)),
        "thousand" => Some((Kind::Scale, 1_000)),
        "million" => Some((Kind::Scale, 1_000_000)),
        "billion" => Some((Kind::Scale, 1_000_000_000)),
        "and" => Some((Kind::And, 0)),
        _ => None,
    }
}

/// Whether `next` may follow `prev` inside one number.
fn may_follow(prev: Kind, next: Kind) -> bool {
    use Kind::*;
    match prev {
        Unit | Teen => matches!(next, Hundred | Scale),
        Ten => matches!(next, Unit | Scale),
        Hundred => matches!(next, And | Unit | Teen | Ten | Scale),
        Scale => matches!(next, And | Unit | Teen | Ten),
        And => matches!(next, Unit | Teen | Ten),
    }
}

/// The value of a run of number words, or None when it is not one number.
fn parse_integer(words: &[&str]) -> Option<u64> {
    let (mut total, mut current) = (0u64, 0u64);
    // Scales must shrink ("two million three thousand"); a repeat means two
    // numbers said back to back ("two thousand five thousand"), not one.
    let mut last_scale = u64::MAX;
    let mut prev: Option<Kind> = None;
    for word in words {
        let (kind, value) = word_value(word)?;
        let starts_ok = matches!(kind, Kind::Unit | Kind::Teen | Kind::Ten);
        if prev.map_or(!starts_ok, |p| !may_follow(p, kind)) {
            return None;
        }
        match kind {
            Kind::Unit | Kind::Teen | Kind::Ten => current = current.checked_add(value)?,
            Kind::Hundred if current >= 100 => return None,
            Kind::Hundred => current = current.max(1) * 100,
            Kind::Scale if value >= last_scale => return None,
            Kind::Scale => {
                total = total.checked_add(current.max(1).checked_mul(value)?)?;
                current = 0;
                last_scale = value;
            }
            Kind::And => {}
        }
        prev = Some(kind);
    }
    if prev == Some(Kind::And) {
        return None;
    }
    total.checked_add(current)
}

/// Splits a token into (leading punctuation, lowercase word parts, trailing punctuation).
fn split_token(token: &str) -> (&str, Vec<String>, &str) {
    let start = token
        .find(|c: char| c.is_alphanumeric())
        .unwrap_or(token.len());
    let end = token
        .rfind(|c: char| c.is_alphanumeric())
        .map_or(start, |i| {
            i + token[i..].chars().next().map_or(1, char::len_utf8)
        });
    let core = &token[start..end];
    let parts = core.split('-').map(str::to_lowercase).collect();
    (&token[..start], parts, &token[end..])
}

fn is_number_token(token: &str) -> bool {
    let (_, parts, _) = split_token(token);
    !parts.is_empty() && parts.iter().all(|p| word_value(p).is_some() && p != "and")
}

fn is_digit_word(token: &str) -> bool {
    let (_, parts, _) = split_token(token);
    parts.len() == 1 && matches!(word_value(&parts[0]), Some((Kind::Unit, _)))
}

pub fn spoken_numbers_to_digits(text: &str) -> String {
    let tokens: Vec<&str> = text.split_whitespace().collect();
    let mut changed = false;
    let mut out: Vec<String> = Vec::with_capacity(tokens.len());
    let mut i = 0;
    while i < tokens.len() {
        if !is_number_token(tokens[i]) {
            out.push(tokens[i].to_string());
            i += 1;
            continue;
        }
        // Collect the run: number words, "and" between them, then an optional
        // "point" + digit words. Trailing punctuation closes the run.
        let mut j = i;
        let mut words: Vec<String> = Vec::new();
        let mut closed = false;
        while j < tokens.len() && !closed {
            let t = tokens[j];
            let (_, parts, trail) = split_token(t);
            let and_inside =
                parts == ["and"] && j + 1 < tokens.len() && is_number_token(tokens[j + 1]);
            if !(is_number_token(t) || and_inside) {
                break;
            }
            words.extend(parts);
            closed = !trail.is_empty();
            j += 1;
        }
        let mut decimals = String::new();
        // "at one point", "at some point": the idiom, not a decimal.
        let idiom = i > 0 && matches!(split_token(tokens[i - 1]).1.as_slice(), [w] if w == "at");
        if !closed
            && !idiom
            && j + 1 < tokens.len()
            && split_token(tokens[j]).1 == ["point"]
            && split_token(tokens[j]).2.is_empty()
            && is_digit_word(tokens[j + 1])
        {
            j += 1;
            while j < tokens.len() && is_digit_word(tokens[j]) {
                let (_, parts, trail) = split_token(tokens[j]);
                decimals.push_str(&word_value(&parts[0]).unwrap().1.to_string());
                j += 1;
                if !trail.is_empty() {
                    break;
                }
            }
        }
        let refs: Vec<&str> = words.iter().map(String::as_str).collect();
        let percent = j < tokens.len()
            && split_token(tokens[j - 1]).2.is_empty()
            && matches!(split_token(tokens[j]).1.as_slice(), [p] if p == "percent");
        let value = parse_integer(&refs);
        let is_figure = value.is_some_and(|v| v >= 10) || !decimals.is_empty() || percent;
        match value {
            Some(v) if is_figure => {
                let lead = split_token(tokens[i]).0;
                let mut s = format!("{lead}{v}");
                if !decimals.is_empty() {
                    s = format!("{s}.{decimals}");
                }
                let last = if percent {
                    s.push('%');
                    j += 1;
                    tokens[j - 1]
                } else {
                    tokens[j - 1]
                };
                s.push_str(split_token(last).2);
                out.push(s);
                changed = true;
                i = j;
            }
            // Not one number (or a lone small word): keep the words as spoken.
            _ => {
                out.extend(tokens[i..j].iter().map(|t| t.to_string()));
                i = j;
            }
        }
    }
    // Rejoining with spaces drops line breaks, so untouched text goes back as is.
    if changed {
        out.join(" ")
    } else {
        text.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::spoken_numbers_to_digits as conv;

    #[test]
    fn figures_become_digits() {
        assert_eq!(conv("Opus five point five medium"), "Opus 5.5 medium");
        assert_eq!(conv("about twenty-five percent of it"), "about 25% of it");
        assert_eq!(conv("ten percent."), "10%.");
        assert_eq!(
            conv("make it one hundred and fifty videos"),
            "make it 150 videos"
        );
        assert_eq!(conv("maybe thirty or forty, fifty"), "maybe 30 or 40, 50");
        assert_eq!(conv("two thousand twenty six"), "2026");
        assert_eq!(conv("zero point two five"), "0.25");
        assert_eq!(conv("Thirteen I G skills"), "13 I G skills");
    }

    #[test]
    fn words_that_are_not_figures_stay() {
        assert_eq!(conv("this one is fine"), "this one is fine");
        assert_eq!(conv("in three days, four days"), "in three days, four days");
        assert_eq!(conv("at two thirty"), "at two thirty");
        assert_eq!(conv("one two three go"), "one two three go");
        assert_eq!(conv("five point"), "five point");
        assert_eq!(conv("bread and butter"), "bread and butter");
        assert_eq!(conv("twenty and"), "20 and");
        assert_eq!(conv("already 13 skills"), "already 13 skills");
        assert_eq!(conv(""), "");
        assert_eq!(conv("café one-on-one"), "café one-on-one");
        // Two numbers said back to back are not added together.
        assert_eq!(
            conv("two thousand five thousand"),
            "two thousand five thousand"
        );
        assert_eq!(conv("two hundred five hundred"), "two hundred five hundred");
        assert_eq!(
            conv("two thousand three million"),
            "two thousand three million"
        );
        assert_eq!(conv("two million three thousand"), "2003000");
        assert_eq!(
            conv("at one point two of them left"),
            "at one point two of them left"
        );
        let long = "nine hundred ".repeat(11);
        assert_eq!(conv(&long), long);
        assert_eq!(conv("line one\nline two"), "line one\nline two");
    }
}
