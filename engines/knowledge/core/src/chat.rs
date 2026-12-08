//! Chat answers by code: what to look for exactly, the numbered evidence a model sees, the cites
//! an answer makes and the numbers it takes from them (KNO.5).

use std::collections::BTreeSet;

use crate::check::wrong_numbers;
use crate::split::sentences;

/// Most characters of evidence shown to the model.
pub const EVIDENCE_CHARS: usize = 6000;

/// Words and symbols of a question to look for exactly: what is in quotes, symbols (`C_p`, `α`,
/// `x^2`), abbreviations (`NPV`, `LBM`), and words mixing letters and digits (`CO2`, `k-epsilon`).
#[must_use]
pub fn exact_terms(question: &str) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    let mut push = |t: &str| {
        let t =
            t.trim_matches(|c: char| matches!(c, '?' | '.' | ',' | ';' | ':' | '!' | '(' | ')'));
        if !t.is_empty() && !out.iter().any(|o| o.eq_ignore_ascii_case(t)) {
            out.push(t.to_string());
        }
    };
    // Quoted.
    for q in ['"', '“', '”', '\'', '`'] {
        let parts: Vec<&str> = question.split(q).collect();
        for (i, p) in parts.iter().enumerate() {
            if i % 2 == 1 && parts.len() > 2 && p.split_whitespace().count() <= 6 {
                push(p);
            }
        }
    }
    for w in question.split_whitespace() {
        let w = w.trim_matches(|c: char| {
            matches!(
                c,
                '?' | '.' | ',' | ';' | ':' | '!' | '(' | ')' | '"' | '“' | '”'
            )
        });
        let letters = w.chars().filter(|c| c.is_alphabetic()).count();
        let upper = w.chars().filter(|c| c.is_uppercase()).count();
        let symbol = w.contains('_')
            || w.contains('^')
            || w.contains('\\')
            || w.chars().any(|c| ('\u{391}'..='\u{3c9}').contains(&c));
        let mixed = letters > 0 && w.chars().any(|c| c.is_ascii_digit());
        let abbreviation = letters >= 2 && upper >= 2 && w.chars().count() <= 10;
        if symbol || mixed || abbreviation {
            push(w);
        }
    }
    out
}

/// One piece of evidence shown to the model.
#[derive(Debug, Clone, PartialEq)]
pub struct Evidence {
    /// 1-based number the model cites.
    pub n: u32,
    /// Paper title (for the model) — short.
    pub paper_title: String,
    /// 1-based page.
    pub page: u32,
    /// The words.
    pub text: String,
}

/// The evidence as the model reads it, within [`EVIDENCE_CHARS`]: `[n] (title, p. 4) text`.
#[must_use]
pub fn evidence_block(ev: &[Evidence], several_papers: bool) -> String {
    let mut out = String::new();
    for e in ev {
        let line = if several_papers {
            format!("[{}] ({}, p. {}) {}\n", e.n, e.paper_title, e.page, e.text)
        } else {
            format!("[{}] (p. {}) {}\n", e.n, e.page, e.text)
        };
        if out.len() + line.len() > EVIDENCE_CHARS {
            break;
        }
        out.push_str(&line);
    }
    out
}

/// The numbers an answer cites: `[3]`, `[2, 5]`, `[2-4]`, `[2–4]`, in order, each once.
#[must_use]
pub fn cites(answer: &str) -> Vec<u32> {
    let mut out: Vec<u32> = vec![];
    for inner in brackets(answer) {
        for part in inner.split(',') {
            let part = part.trim();
            if let Some((a, b)) = part.split_once(['-', '–']) {
                if let (Ok(a), Ok(b)) = (a.trim().parse::<u32>(), b.trim().parse::<u32>())
                    && a <= b
                    && b - a < 20
                {
                    for n in a..=b {
                        if !out.contains(&n) {
                            out.push(n);
                        }
                    }
                }
            } else if let Ok(n) = part.parse::<u32>()
                && !out.contains(&n)
            {
                out.push(n);
            }
        }
    }
    out
}

/// What is inside `[...]` that holds only digits, commas, dashes and spaces.
fn brackets(s: &str) -> Vec<&str> {
    let mut out = vec![];
    let mut rest = s;
    while let Some(a) = rest.find('[') {
        let after = &rest[a + 1..];
        let Some(b) = after.find(']') else { break };
        let inner = &after[..b];
        if !inner.is_empty()
            && inner
                .chars()
                .all(|c| c.is_ascii_digit() || matches!(c, ',' | '-' | '–' | ' '))
        {
            out.push(inner);
        }
        rest = &after[b + 1..];
    }
    out
}

/// The answer without its cite marks.
#[must_use]
pub fn without_cites(answer: &str) -> String {
    let mut s = answer.to_string();
    for inner in brackets(answer) {
        s = s.replace(&format!("[{inner}]"), "");
    }
    crate::squash(&s.replace(" .", ".").replace(" ,", ","))
}

/// The answer checked against what it cites: a sentence holding a number that none of its cites
/// (or, without cites of its own, none of the answer's cites) holds is taken out. Returns the kept
/// answer and the cites whose numbers were wrongly taken.
#[must_use]
pub fn check_numbers(
    answer: &str,
    text_of: &dyn Fn(u32) -> Option<String>,
) -> (String, BTreeSet<u32>) {
    let all = cites(answer);
    let mut kept = vec![];
    let mut wrong = BTreeSet::new();
    for s in sentences(answer) {
        let own = cites(&s);
        let from = if own.is_empty() { all.clone() } else { own };
        let source: String = from
            .iter()
            .filter_map(|n| text_of(*n))
            .collect::<Vec<_>>()
            .join(" ");
        if wrong_numbers(&without_cites(&s), &source).is_empty() {
            kept.push(s);
        } else {
            wrong.extend(from);
        }
    }
    (kept.join(" "), wrong)
}

/// An answer in Markdown checked against what it cites (KNO.5, CONTRACT *Chatting* 6).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Checked {
    /// The answer kept, its lines, list marks and code as written.
    pub answer: String,
    /// Cites whose numbers were wrongly taken.
    pub wrong: BTreeSet<u32>,
    /// Paragraphs and list items citing nothing.
    pub uncited: u32,
}

/// The mark a Markdown line starts with (indent, quote, bullet, number, task box) and the rest.
fn line_mark(line: &str) -> (&str, &str) {
    let b = line.as_bytes();
    let mut i = 0;
    let skip_spaces = |i: &mut usize| {
        while *i < b.len() && b[*i] == b' ' {
            *i += 1;
        }
    };
    skip_spaces(&mut i);
    while i < b.len() && b[i] == b'>' {
        i += 1;
        skip_spaces(&mut i);
    }
    if i + 1 < b.len() && matches!(b[i], b'-' | b'*' | b'+') && b[i + 1] == b' ' {
        i += 2;
    } else {
        let d = b[i..].iter().take_while(|c| c.is_ascii_digit()).count();
        if d > 0
            && d < 4
            && i + d + 1 < b.len()
            && matches!(b[i + d], b'.' | b')')
            && b[i + d + 1] == b' '
        {
            i += d + 2;
        }
    }
    let rest = &line[i..];
    for box_ in ["[ ] ", "[x] ", "[X] "] {
        if rest.starts_with(box_) {
            i += 4;
        }
    }
    line.split_at(i)
}

/// What a sentence says in words: formulas and inline code taken out (their digits are not
/// claims taken from a source).
fn prose(s: &str) -> String {
    let mut out = String::new();
    let mut skip: Option<char> = None;
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        match skip {
            Some(end) => {
                if c == end {
                    skip = None;
                    if end == '$' && chars.peek() == Some(&'$') {
                        chars.next();
                    }
                }
            }
            None if c == '`'
                || (c == '$'
                    && chars
                        .peek()
                        .is_some_and(|n| !n.is_ascii_digit() && *n != ' ')) =>
            {
                skip = Some(c);
                if c == '$' && chars.peek() == Some(&'$') {
                    chars.next();
                }
            }
            None => out.push(c),
        }
    }
    out
}

/// The answer checked line by line: fenced code, display formulas, headings and rules are kept
/// as written; in other lines a sentence holding a number that none of its cites (or, without
/// cites of its own, none of the answer's) holds is taken out; a paragraph or list item that
/// cites nothing is counted (a line ending in `:` and table rows need no cite of their own).
#[must_use]
pub fn check_answer(answer: &str, text_of: &dyn Fn(u32) -> Option<String>) -> Checked {
    let all = cites(answer);
    let source_of = |from: &[u32]| -> String {
        from.iter()
            .filter_map(|n| text_of(*n))
            .collect::<Vec<_>>()
            .join(" ")
    };
    let mut out: Vec<String> = vec![];
    let mut wrong = BTreeSet::new();
    let mut uncited = 0;
    let mut fence: Option<&str> = None;
    let mut math = false;
    for line in answer.trim().lines() {
        let t = line.trim_start();
        if let Some(f) = fence {
            if t.starts_with(f) {
                fence = None;
            }
            out.push(line.to_string());
            continue;
        }
        if let Some(f) = ["```", "~~~"].into_iter().find(|f| t.starts_with(f)) {
            fence = Some(f);
            out.push(line.to_string());
            continue;
        }
        if math {
            math = !t.trim_end().ends_with("$$");
            out.push(line.to_string());
            continue;
        }
        if let Some(rest) = t.strip_prefix("$$") {
            math = !rest.contains("$$");
            out.push(line.to_string());
            continue;
        }
        let rule = t.len() >= 3 && t.chars().all(|c| matches!(c, '-' | '*' | '_' | ' '));
        if t.is_empty() || t.starts_with('#') || rule {
            out.push(line.to_string());
            continue;
        }
        if t.starts_with('|') {
            // A table row: its numbers must stand in the answer's sources.
            let row = without_cites(t);
            if t.chars().all(|c| matches!(c, '|' | '-' | ':' | ' '))
                || wrong_numbers(&prose(&row), &source_of(&all)).is_empty()
            {
                out.push(line.to_string());
            } else {
                wrong.extend(all.iter().copied());
            }
            continue;
        }
        let (mark, body) = line_mark(line);
        let mut kept = vec![];
        for s in sentences(body) {
            let own = cites(&s);
            let from = if own.is_empty() { all.clone() } else { own };
            if wrong_numbers(&prose(&without_cites(&s)), &source_of(&from)).is_empty() {
                kept.push(s);
            } else {
                wrong.extend(from);
            }
        }
        if kept.is_empty() {
            continue;
        }
        let text = kept.join(" ");
        let lead_in = text.trim_end().trim_end_matches(['*', '_']).ends_with(':');
        if cites(&text).is_empty() && !lead_in {
            uncited += 1;
        }
        out.push(format!("{mark}{text}"));
    }
    Checked {
        answer: out.join("\n").trim().to_string(),
        wrong,
        uncited,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn symbols_abbreviations_and_quotes_are_looked_for_exactly() {
        let t =
            exact_terms("What is C_p and the \"heat capacity ratio\" for CO2 in the NPV model?");
        assert!(t.contains(&"C_p".to_string()), "{t:?}");
        assert!(t.contains(&"heat capacity ratio".to_string()), "{t:?}");
        assert!(
            t.contains(&"CO2".to_string()) && t.contains(&"NPV".to_string()),
            "{t:?}"
        );
        assert!(!t.iter().any(|x| x == "What" || x == "model"));
        assert_eq!(exact_terms("How does it work?").len(), 0);
    }

    #[test]
    fn cites_are_read_in_every_form() {
        assert_eq!(
            cites("A [2]. B [1, 3]. C [4–6] and [2]."),
            vec![2, 1, 3, 4, 5, 6]
        );
        assert_eq!(cites("See Fig. [a] and [ ].").len(), 0);
        assert_eq!(without_cites("It rose by 5% [2]."), "It rose by 5%.");
    }

    #[test]
    fn a_number_not_in_its_passage_is_taken_out() {
        let text = |n: u32| match n {
            1 => Some("The error is 1.2 % for the cylinder.".to_string()),
            2 => Some("Training took 10000 iterations.".to_string()),
            _ => None,
        };
        let (kept, wrong) =
            check_numbers("The error is 1.2% [1]. It took 500 iterations [2].", &text);
        assert_eq!(kept, "The error is 1.2% [1].");
        assert_eq!(wrong.into_iter().collect::<Vec<_>>(), vec![2]);
        let (kept, wrong) = check_numbers("Training took 10,000 iterations [2].", &text);
        assert!(wrong.is_empty(), "{kept}");
    }

    #[test]
    fn a_markdown_answer_keeps_its_shape_and_counts_what_cites_nothing() {
        let text = |n: u32| match n {
            1 => Some("The loss weights the residual of the PDE by 0.5.".to_string()),
            2 => Some("Training took 10000 iterations on 2 GPUs.".to_string()),
            _ => None,
        };
        let answer = "## How it is trained\n\n**The steps are:**\n\n1. The residual is weighted by 0.5 [1].\n2. It ran for 500 iterations [2].\n- [ ] Plain words with no source.\n\n$$\nL = 3 x^2 + 7\n$$\n\n```python\nfor i in range(42):\n    pass\n```\n\nThe energy is $E = 9 m c^2$ and `n_iter = 77` [2].";
        let c = check_answer(answer, &text);
        // The wrong number goes with its sentence; list marks, the formula and the code stay.
        assert!(!c.answer.contains("500"), "{}", c.answer);
        assert!(
            c.answer.contains("1. The residual is weighted by 0.5 [1]."),
            "{}",
            c.answer
        );
        assert!(c.answer.contains("- [ ] Plain words with no source."));
        assert!(c.answer.contains("L = 3 x^2 + 7") && c.answer.contains("range(42)"));
        assert!(
            c.answer
                .contains("## How it is trained\n\n**The steps are:**")
        );
        // Digits inside a formula or code are not claims.
        assert!(c.answer.contains("$E = 9 m c^2$"), "{}", c.answer);
        assert_eq!(c.wrong.into_iter().collect::<Vec<_>>(), vec![2]);
        // The task line cites nothing; the line ending in a colon needs nothing.
        assert_eq!(c.uncited, 1);
    }

    #[test]
    fn a_table_row_with_a_number_from_nowhere_is_taken_out() {
        let text = |n: u32| (n == 1).then(|| "Accuracy was 91.2 % on the test set.".to_string());
        let c = check_answer(
            "| Set | Accuracy |\n|---|---|\n| test | 91.2% |\n| train | 99.9% |\n\nSee the table [1].",
            &text,
        );
        assert!(
            c.answer.contains("| test | 91.2% |") && !c.answer.contains("99.9"),
            "{}",
            c.answer
        );
        assert_eq!(c.uncited, 0);
    }
}
