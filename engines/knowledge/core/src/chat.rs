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
}
