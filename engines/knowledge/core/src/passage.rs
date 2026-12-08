//! Passages: a section's sentences gathered into pieces of about 700 characters, each located on
//! its pages and given a kind (KNO.2).

use ep_knowledge_contract::{PaperId, Passage, PassageKind, Role};

use crate::locate::{PageChars, locate, quads};

/// About this many characters in a passage.
pub const SIZE: usize = 700;
/// A rest shorter than this is added to the passage before it.
const REST: usize = 200;

/// A section of the paper: its sentences with their page.
#[derive(Debug, Clone)]
pub struct Section {
    /// `s<n>`, as in the digest.
    pub id: String,
    /// Heading.
    pub title: String,
    /// Role.
    pub role: Role,
    /// `(page, sentence)`, in order.
    pub sentences: Vec<(u32, String)>,
}

/// The passages of a paper. Passages that cannot be located on their pages are left out.
#[must_use]
pub fn passages(paper: &PaperId, sections: &[Section], pages: &[PageChars<'_>]) -> Vec<Passage> {
    let mut out = vec![];
    for s in sections {
        if matches!(s.role, Role::References) {
            continue;
        }
        for group in gather(&s.sentences) {
            let text = group
                .iter()
                .map(|(_, t)| t.as_str())
                .collect::<Vec<_>>()
                .join(" ");
            let from = group.first().map_or(1, |g| g.0);
            let to = group.last().map_or(from, |g| g.0);
            let window: Vec<PageChars<'_>> = pages
                .iter()
                .filter(|p| p.page + 1 >= from && p.page <= to + 1)
                .copied()
                .collect();
            let Some(found) = locate(&window, &text, Some(from)) else {
                continue;
            };
            let q: Vec<_> = found
                .spans
                .iter()
                .flat_map(|&(pi, a, e)| quads(&window[pi], a, e))
                .collect();
            if q.is_empty() {
                continue;
            }
            let n = u32::try_from(out.len()).unwrap_or(u32::MAX);
            let first = q.first().map_or(from, |q| q.page);
            let last = q.last().map_or(to, |q| q.page);
            out.push(Passage {
                id: format!("{paper}/{n}"),
                paper: *paper,
                n,
                section: s.id.clone(),
                section_title: s.title.clone(),
                role: s.role,
                kind: kind_of(
                    s.role,
                    &group.iter().map(|g| g.1.as_str()).collect::<Vec<_>>(),
                ),
                pages: [first, last],
                text,
                quads: q,
            });
        }
    }
    out
}

/// Sentences gathered into groups of about [`SIZE`] characters; each group after the first starts
/// with the last sentence of the one before.
fn gather(sentences: &[(u32, String)]) -> Vec<Vec<(u32, String)>> {
    let mut out: Vec<Vec<(u32, String)>> = vec![];
    let mut cur: Vec<(u32, String)> = vec![];
    let mut len = 0usize;
    let mut fresh = 0usize; // sentences in `cur` not already in the group before
    for s in sentences {
        let n = s.1.chars().count();
        cur.push(s.clone());
        len += n + 1;
        fresh += 1;
        if len >= SIZE {
            let last = cur.last().cloned();
            out.push(std::mem::take(&mut cur));
            fresh = 0;
            len = 0;
            if let Some(l) = last
                && l.1.chars().count() < SIZE / 2
            {
                len = l.1.chars().count() + 1;
                cur.push(l);
            }
        }
    }
    if fresh > 0 {
        match out.last_mut() {
            Some(prev) if len < REST => prev.extend(cur.into_iter().skip(1)),
            _ => out.push(cur),
        }
    }
    out
}

/// What a passage mostly does.
#[must_use]
pub fn kind_of(role: Role, sentences: &[&str]) -> PassageKind {
    if sentences.iter().any(|s| defines(s)) {
        return PassageKind::Definition;
    }
    match role {
        Role::Method | Role::Data => PassageKind::Method,
        Role::Results | Role::Discussion | Role::Conclusion => PassageKind::Result,
        _ if sentences.iter().any(|s| reports(s)) => PassageKind::Result,
        _ => PassageKind::Text,
    }
}

/// Phrases that define.
const DEFINING: [&str; 14] = [
    " is defined as ",
    " are defined as ",
    " is defined by ",
    "we define ",
    " denotes ",
    " denote ",
    " refers to ",
    " is called ",
    " are called ",
    " we call ",
    " is known as ",
    " stands for ",
    " is termed ",
    " is the term ",
];

/// Whether a sentence defines something.
#[must_use]
pub fn defines(sentence: &str) -> bool {
    let low = format!(" {} ", sentence.to_lowercase());
    DEFINING.iter().any(|p| low.contains(p))
        || low.trim_start().starts_with("let ") && low.contains(" be ")
        || !abbreviations(sentence).is_empty()
}

/// Whether a sentence defines `term` (the term stands in it, and it defines).
#[must_use]
pub fn defines_term(sentence: &str, term: &str) -> bool {
    let low = sentence.to_lowercase();
    let t = term.to_lowercase();
    if !low.contains(&t) {
        return false;
    }
    abbreviations(sentence)
        .iter()
        .any(|(long, short)| long.to_lowercase() == t || short.to_lowercase() == t)
        || defines(sentence)
}

/// Words that report a measurement.
const REPORTING: [&str; 10] = [
    "achiev",
    "outperform",
    "improv",
    "reduc",
    "increas",
    "decreas",
    "accuracy",
    "error",
    "faster",
    "lower",
];

/// Whether a sentence reports a measured number.
#[must_use]
pub fn reports(sentence: &str) -> bool {
    let low = sentence.to_lowercase();
    low.chars().any(|c| c.is_ascii_digit())
        && (low.contains('%') || REPORTING.iter().any(|w| low.contains(w)))
}

/// "long form (ABBR)" pairs in a sentence: the shortest run of words before the brackets whose
/// first letter is the abbreviation's and that holds all its letters in order.
#[must_use]
pub fn abbreviations(sentence: &str) -> Vec<(String, String)> {
    let mut out = vec![];
    let mut rest = sentence;
    let mut before = String::new();
    while let Some(open) = rest.find('(') {
        before.push_str(&rest[..open]);
        let after = &rest[open + 1..];
        let Some(close) = after.find(')') else { break };
        let short = after[..close].trim();
        if is_abbreviation(short)
            && let Some(long) = long_form(&before, short)
        {
            out.push((long, short.to_string()));
        }
        before.push_str(&rest[open..=open + close + 1]);
        rest = &after[close + 1..];
    }
    out
}

fn is_abbreviation(s: &str) -> bool {
    let n = s.chars().count();
    (2..=10).contains(&n)
        && !s.contains(' ')
        && s.chars().next().is_some_and(char::is_alphabetic)
        && s.chars().filter(|c| c.is_uppercase()).count() >= 2
        && s.chars().all(|c| c.is_alphanumeric() || c == '-')
}

fn long_form(before: &str, short: &str) -> Option<String> {
    let words: Vec<&str> = before.split_whitespace().collect();
    let letters: Vec<char> = short
        .chars()
        .filter(|c| c.is_alphabetic())
        .flat_map(char::to_lowercase)
        .collect();
    let first = *letters.first()?;
    let most = letters.len() + 5;
    for take in 1..=most.min(words.len()) {
        let cand = &words[words.len() - take..];
        let w0 = cand[0].trim_matches(|c: char| !c.is_alphanumeric());
        if !w0.to_lowercase().starts_with(first) || take < letters.len().min(2) {
            continue;
        }
        let long = cand.join(" ");
        let low = long.to_lowercase();
        let mut it = low.chars();
        if letters.iter().all(|l| it.any(|c| c == *l)) {
            return Some(
                long.trim_matches(|c: char| !c.is_alphanumeric())
                    .to_string(),
            );
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn abbreviations_are_found_by_pattern() {
        let a = abbreviations("We compute the net present value (NPV) of each option.");
        assert_eq!(a, vec![("net present value".into(), "NPV".into())]);
        let a = abbreviations("A convolutional neural network (CNN) and a (b) remark.");
        assert_eq!(
            a,
            vec![("convolutional neural network".into(), "CNN".into())]
        );
        assert_eq!(
            abbreviations("See Figure 3 (left)."),
            [] as [(std::string::String, std::string::String); 0]
        );
    }

    #[test]
    fn kinds_follow_the_section_and_the_sentences() {
        assert_eq!(
            kind_of(
                Role::Introduction,
                &["The Reynolds number is defined as the ratio of forces."]
            ),
            PassageKind::Definition
        );
        assert_eq!(
            kind_of(Role::Method, &["We train for ten epochs."]),
            PassageKind::Method
        );
        assert_eq!(
            kind_of(Role::Introduction, &["Our model achieves 93.1% accuracy."]),
            PassageKind::Result
        );
        assert_eq!(
            kind_of(Role::Introduction, &["Heat flows."]),
            PassageKind::Text
        );
        assert!(defines_term("Let x be the state vector.", "x"));
        assert!(!defines_term("The state vector grows.", "x vector"));
    }

    #[test]
    fn sentences_are_gathered_with_one_overlapping() {
        let s: Vec<(u32, String)> = (0..12)
            .map(|i| (1 + i / 6, format!("Sentence {i} {}.", "word ".repeat(20))))
            .collect();
        let g = gather(&s);
        assert!(g.len() >= 2);
        for w in g.windows(2) {
            assert_eq!(w[0].last(), w[1].first(), "overlap");
        }
        for p in &g {
            let n: usize = p.iter().map(|x| x.1.len() + 1).sum();
            assert!(n <= SIZE + 300, "{n}");
        }
        let all: Vec<_> = g.concat();
        assert!(s.iter().all(|x| all.contains(x)), "nothing lost");
    }
}
