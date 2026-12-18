//! Mentions and citation markers in the text, deterministic (P1.M4.LNK.1–2; plan
//! 2026-12-12 A3–A4).
//!
//! Mentions: "Fig. 3", "Figure 3(b)", "Figs. 2B, 3 and 6B", "Figures 4–7", "Table S2",
//! "Supplementary Fig. 1", "Extended Data Fig. 2", "Eqs. (5)–(7)", "Section 4.2", "Appendix B.2",
//! "Theorem 1", "Algorithm 2", "Box 1", "Supplementary Data 3", "شکل ۳". A caption's own label
//! ("Figure 3:" starting a line, "FIGURE 1  Sustainability …") is not a mention. Every number is
//! kept with its panel letter; supplementary numbers are marked as not in the PDF.
//!
//! Citation markers: "[12]", "[3–5, 9]", "Ref. 12", "refs 3–5"; raised small numbers
//! ("emissions¹,²"); "(Smith et al., 2020a, b; Lee & Kim 2019)", "(EC, 2021a)", "(see Smith,
//! 2019, 2020)"; "Smith et al. (2020)"; and the PDF's own links into the reference list.

use std::sync::LazyLock;

use ep_document_contract::{
    CitationMarker, Link, LinkTarget, MarkerStyle, Mention, MentionKind, MentionTarget, Missing,
    PageText, Reference,
};
use ep_types::PageRect;
use regex::Regex;

use super::{ascii_digits, median, quads, text_in};

fn re(s: &str) -> Regex {
    Regex::new(s).unwrap_or_else(|_| unreachable!())
}

// ------------------------------------------------------------------------------ mentions ----

/// One number of a mention: optional prefix (S, A–H), digits with dots, optional panel letter.
const TOKEN: &str = r"\(?(?:[SA-H]\.?)?[0-9\u{6f0}-\u{6f9}]{1,3}(?:\.[0-9]{1,2}){0,2}(?:\([a-zA-Z]\)|[a-zA-Z]\b)?\)?";
/// An appendix letter on its own: "Appendix A", "Appendix B.2".
const LETTER: &str = r"[A-H](?:\.[0-9]{1,2})?\b";

static MENTION: LazyLock<Regex> = LazyLock::new(|| {
    re(&format!(
        r"(?i)\b((?:(?:supplementary|suppl\.|extended\s+data)\s+)?(?:figs?\.?|figures?|tables?|tabs?\.|eqs?\.|equations?|sec(?:tion)?s?\.?|appendix|appendices|app\.|theorems?|thms?\.|lemmas?|lemmata|definitions?|defs?\.|propositions?|props?\.|corollar(?:y|ies)|algorithms?|alg\.|box(?:es)?|data|notes?|methods?)|§)\s?((?:{TOKEN}|{LETTER})(?:\s*(?:[-–—]|to|,\s*and|,|and|&)\s*(?:{TOKEN}|{LETTER}))*)|(شکل|جدول|معادله)\s*([0-9\u{{6f0}}-\u{{6f9}}]{{1,3}})"
    ))
});
/// Pieces of a mention's number list.
static PIECE: LazyLock<Regex> = LazyLock::new(|| {
    re(
        r"([SA-H]\.?)?([0-9\u{6f0}-\u{6f9}]{1,3}(?:\.[0-9]{1,2}){0,2})(?:\(([a-zA-Z])\)|([a-zA-Z])\b)?|\b([A-H](?:\.[0-9]{1,2})?)\b",
    )
});
static RANGE: LazyLock<Regex> = LazyLock::new(|| re(r"^\s*\)?\s*(?:[-–—]|to)\s*\(?\s*$"));

/// The kind named by a mention's words, and whether they say "supplementary".
fn kind_of(words: &str) -> Option<(MentionKind, bool)> {
    let w = words.to_lowercase();
    let supplementary =
        w.starts_with("supplementary") || w.starts_with("suppl.") || w.starts_with("extended");
    let last = w.split_whitespace().last().unwrap_or("");
    let kind = if last.starts_with("fig") || w == "شکل" {
        MentionKind::Figure
    } else if last.starts_with("tab") || w == "جدول" {
        MentionKind::Table
    } else if last.starts_with("eq") || w == "معادله" {
        MentionKind::Equation
    } else if last.starts_with("sec") || last == "§" {
        MentionKind::Section
    } else if last.starts_with("app") {
        MentionKind::Appendix
    } else if last.starts_with("theorem")
        || last.starts_with("thm")
        || last.starts_with("lemma")
        || last.starts_with("definition")
        || last.starts_with("def")
        || last.starts_with("proposition")
        || last.starts_with("prop")
        || last.starts_with("corollar")
        || last.starts_with("box")
    {
        MentionKind::Statement
    } else if last.starts_with("alg") {
        MentionKind::Algorithm
    } else if (last.starts_with("data") || last.starts_with("note") || last.starts_with("method"))
        && supplementary
    {
        MentionKind::Supplementary
    } else {
        return None;
    };
    Some((kind, supplementary))
}

/// Every number of a mention with its panel, ranges expanded ("4–7" → 4, 5, 6, 7; "S2–S4").
fn targets(list: &str, supplementary: bool, kind: MentionKind) -> Vec<MentionTarget> {
    let mut out: Vec<MentionTarget> = Vec::new();
    let mut prev_end = 0;
    let mut prev: Option<(String, u32)> = None; // (prefix, integer) of the last plain number
    for c in PIECE.captures_iter(list) {
        let Some(m) = c.get(0) else { continue };
        let between = &list[prev_end..m.start()];
        prev_end = m.end();
        let (prefix, digits, panel) = if let Some(letter) = c.get(5) {
            // A bare letter is an appendix label ("Appendix A"), else a panel of the last number.
            if kind == MentionKind::Appendix {
                (String::new(), letter.as_str().to_string(), None)
            } else {
                if let Some(t) = out.last().cloned()
                    && t.panel.is_some()
                    && letter.as_str().len() == 1
                {
                    out.push(MentionTarget {
                        panel: Some(letter.as_str().to_string()),
                        ..t
                    });
                }
                continue;
            }
        } else {
            let prefix = c.get(1).map_or("", |p| p.as_str()).to_string();
            let digits = ascii_digits(c.get(2).map_or("", |d| d.as_str()));
            let panel = c.get(3).or(c.get(4)).map(|p| p.as_str().to_string());
            (prefix, digits, panel)
        };
        let prefix = if supplementary
            && prefix.is_empty()
            && matches!(kind, MentionKind::Figure | MentionKind::Table)
        {
            "S".to_string()
        } else {
            prefix
        };
        // A range: fill the numbers between ("Figures 4–7", "Tables S2–S4").
        if RANGE.is_match(between)
            && let Some((pp, a)) = &prev
            && *pp == prefix
            && let Ok(b) = digits.parse::<u32>()
            && b > *a
            && b - a <= 30
        {
            for k in a + 1..b {
                out.push(target(&prefix, &k.to_string(), None, supplementary, kind));
            }
        }
        prev = digits.parse::<u32>().ok().map(|n| (prefix.clone(), n));
        let t = target(&prefix, &digits, panel, supplementary, kind);
        if !out
            .iter()
            .any(|o| o.number == t.number && o.panel == t.panel)
        {
            out.push(t);
        }
    }
    out
}

fn target(
    prefix: &str,
    digits: &str,
    panel: Option<String>,
    supplementary: bool,
    kind: MentionKind,
) -> MentionTarget {
    let number = format!("{prefix}{digits}");
    let missing = (supplementary
        || kind == MentionKind::Supplementary
        || (prefix == "S" && matches!(kind, MentionKind::Figure | MentionKind::Table)))
    .then_some(Missing::Supplementary);
    MentionTarget {
        number,
        panel,
        object: None,
        missing,
        review: None,
    }
}

/// Byte offset → character index in `s`.
fn char_index(s: &str, byte: usize) -> u32 {
    u32::try_from(s[..byte].chars().count()).unwrap_or(u32::MAX)
}

/// Mentions on a page (objects are filled in by the caller, which knows the paper's objects).
#[must_use]
pub fn mentions(pt: &PageText) -> Vec<Mention> {
    let text = &pt.text;
    let mut out = Vec::new();
    for c in MENTION.captures_iter(text) {
        let Some(m) = c.get(0) else { continue };
        let (Some(w), Some(n)) = (c.get(1).or(c.get(3)), c.get(2).or(c.get(4))) else {
            continue;
        };
        let (word, list) = (w.as_str(), n.as_str());
        let Some((kind, supplementary)) = kind_of(word) else {
            continue;
        };
        // "Box" only with a capital (a box of the figure is not "Box 1").
        if word.to_lowercase().starts_with("box") && !word.starts_with('B') {
            continue;
        }
        // A caption's own label: at the start of a line and followed by ':', '.', '|' or a wide
        // space, or set in capitals ("FIGURE 1").
        let line_start = text[..m.start()].rfind('\n').map_or(0, |i| i + 1);
        let at_line_start = text[line_start..m.start()].trim().is_empty();
        let rest = text[m.end()..].split('\n').next().unwrap_or("");
        // The label alone on its line ("Table 1⏎Swedish MFH …") reads as a line break after it.
        let after = if rest.trim().is_empty() {
            '\n'
        } else {
            rest.chars().next().unwrap_or(' ')
        };
        let caps = word
            .chars()
            .filter(char::is_ascii_alphabetic)
            .all(|c| c.is_ascii_uppercase())
            && word.chars().filter(char::is_ascii_alphabetic).count() >= 4;
        let mut ts = targets(list, supplementary, kind);
        let one = ts.len() == 1 && !m.as_str().trim_end().ends_with(')');
        if at_line_start
            && one
            && (matches!(after, ':' | '.' | '|' | '\n' | '\u{2002}' | '\u{2003}') || caps)
        {
            continue;
        }
        if ts.is_empty() {
            continue;
        }
        if kind == MentionKind::Section
            && ts
                .iter()
                .all(|t| t.number.parse::<u32>().is_ok_and(|n| n > 50))
        {
            continue;
        }
        // The matched text without a trailing separator or a closing bracket of the sentence.
        let mut matched = m.as_str().trim_end_matches([',', ' ', '\n', ';', '.']);
        if matched.ends_with(')') && matched.matches('(').count() < matched.matches(')').count() {
            matched = &matched[..matched.len() - 1];
        }
        let start = char_index(text, m.start());
        let end = start + u32::try_from(matched.chars().count()).unwrap_or(0);
        let mut numbers: Vec<String> = Vec::new();
        for t in &ts {
            if !numbers.contains(&t.number) {
                numbers.push(t.number.clone());
            }
        }
        ts.dedup_by(|a, b| a.number == b.number && a.panel == b.panel);
        out.push(Mention {
            kind,
            text: matched.replace('\n', " "),
            numbers,
            quads: quads(pt, start, end),
            target: None,
            targets: ts,
            word: word.split_whitespace().collect::<Vec<_>>().join(" "),
        });
    }
    out
}

// ------------------------------------------------------------------------ name matching ----

/// Letters and digits only, lower case, accents and stray marks dropped: "Ågren" → "agren",
/// "Hyv¨onen" → "hyvonen", "Hur­ mekoski" → "hurmekoski".
#[must_use]
pub fn fold(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        let c = match c {
            'à'..='å' | 'À'..='Å' | 'ā' | 'ą' | 'ă' => 'a',
            'è'..='ë' | 'È'..='Ë' | 'ē' | 'ę' | 'ě' => 'e',
            'ì'..='ï' | 'Ì'..='Ï' | 'ı' => 'i',
            'ò'..='ö' | 'ø' | 'Ò'..='Ö' | 'Ø' | 'ő' => 'o',
            'ù'..='ü' | 'Ù'..='Ü' | 'ű' | 'ů' => 'u',
            'ñ' | 'Ñ' | 'ń' | 'ň' => 'n',
            'ç' | 'Ç' | 'č' | 'ć' => 'c',
            'š' | 'ś' | 'Š' => 's',
            'ž' | 'ź' | 'ż' | 'Ž' => 'z',
            'ř' => 'r',
            'ł' | 'Ł' => 'l',
            'ý' | 'ÿ' => 'y',
            'ß' => {
                out.push_str("ss");
                continue;
            }
            'ﬁ' => {
                out.push_str("fi");
                continue;
            }
            'ﬂ' => {
                out.push_str("fl");
                continue;
            }
            c => c,
        };
        if c.is_alphanumeric() {
            out.extend(c.to_lowercase());
        }
    }
    out
}

/// The entry an author–year citation names. `phrase` is the author part as printed ("Smith et
/// al.", "Favero & Massetti", "EC", "Swedish Wood"); returns the entry and how sure the match is.
fn entry_for(
    refs: &[Reference],
    phrase: &str,
    year: &str,
    suffix: Option<&str>,
) -> Option<(u32, f32)> {
    static SPLIT: LazyLock<Regex> = LazyLock::new(|| re(r"\s+(?:and|&)\s+|\s+et\s*al\.?"));
    let phrase = phrase.trim().trim_end_matches([',', ' ']);
    let mut names = SPLIT.split(phrase).map(str::trim).filter(|n| !n.is_empty());
    let first = names.next()?;
    let others: Vec<String> = names.map(fold).filter(|n| n.len() >= 2).collect();
    let first_f = fold(first);
    if first_f.len() < 2 {
        return None;
    }
    let whole = fold(phrase.split(" et al").next().unwrap_or(phrase));
    let names_of = |r: &Reference| {
        let t = fold(&r.text);
        t.starts_with(&first_f)
            || r.aliases.iter().any(|a| fold(a) == first_f)
            || r.authors
                .first()
                .is_some_and(|a| fold(a).starts_with(&first_f))
    };
    let mut hits: Vec<&Reference> = refs
        .iter()
        .filter(|r| r.year.as_deref() == Some(year) && names_of(r))
        .collect();
    if hits.len() > 1 && !others.is_empty() {
        let head = |r: &Reference| fold(&r.text.chars().take(160).collect::<String>());
        let narrowed: Vec<&Reference> = hits
            .iter()
            .copied()
            .filter(|r| others.iter().all(|o| head(r).contains(o.as_str())))
            .collect();
        if !narrowed.is_empty() {
            hits = narrowed;
        }
    }
    if hits.len() > 1 {
        // "Swedish Wood" over "Swedish University …": the whole name, then the most specific.
        let narrowed: Vec<&Reference> = hits
            .iter()
            .copied()
            .filter(|r| {
                fold(&r.text).starts_with(&whole) || r.aliases.iter().any(|a| fold(a) == whole)
            })
            .collect();
        if !narrowed.is_empty() {
            hits = narrowed;
        }
    }
    if hits.len() > 1 && others.is_empty() && !phrase.contains("et al") {
        // A single author cited alone: prefer the entry with one author.
        let alone: Vec<&Reference> = hits
            .iter()
            .copied()
            .filter(|r| r.authors.len() <= 1)
            .collect();
        if alone.len() == 1 {
            hits = alone;
        }
    }
    match suffix {
        Some(s) => {
            let with: Vec<&Reference> = hits
                .iter()
                .copied()
                .filter(|r| r.year_suffix.as_deref() == Some(s))
                .collect();
            if !with.is_empty() {
                hits = with;
            }
        }
        None if hits.len() > 1 => {
            let without: Vec<&Reference> = hits
                .iter()
                .copied()
                .filter(|r| r.year_suffix.is_none())
                .collect();
            if !without.is_empty() {
                hits = without;
            }
        }
        None => {}
    }
    let first_hit = hits.first()?;
    Some((first_hit.index, if hits.len() == 1 { 1.0 } else { 0.6 }))
}

// ------------------------------------------------------------------------------- markers ----

static BRACKETS: LazyLock<Regex> =
    LazyLock::new(|| re(r"\[(\s*\d{1,3}(?:\s*[-–,;]\s*\d{1,3})*\s*)\]"));
static REFS_WORD: LazyLock<Regex> =
    LazyLock::new(|| re(r"(?i)\brefs?\.?\s+(\d{1,3}(?:\s*(?:[-–,]|and)\s*\d{1,3})*)"));
/// A bracketed group holding at least one year: the candidates for author–year citations.
static PAREN: LazyLock<Regex> =
    LazyLock::new(|| re(r"\(([^()]{4,600}?(?:19|20)\d{2}[a-z]?[^()]{0,200}?)\)"));
/// Within a group: a citation is a name phrase followed by one or more years.
static CITE: LazyLock<Regex> = LazyLock::new(|| {
    re(
        r"((?:(?:van|von|de|der|den|da|di|du|le|la|del)\s+)*\p{Lu}[\p{L}'’\-\u{ad}\u{a8}\u{b4}\u{2dc}`\s.&]*?(?:\s+et\s*al\.?)?),?\s+((?:(?:19|20)\d{2}[a-z]?(?:,\s*[a-z]\b)*(?:\s*,\s*|\s+and\s+)?)+)",
    )
});
static YEAR_PART: LazyLock<Regex> =
    LazyLock::new(|| re(r"((?:19|20)\d{2})([a-z])?((?:,\s*[a-z]\b)*)"));
static NARRATIVE: LazyLock<Regex> = LazyLock::new(|| {
    re(
        r"\b((?:(?:van|von|de|der|den|da|di|du|le|la|del)\s+)*\p{Lu}(?:[\p{L}'’\-]|\u{ad}\s*)+(?:\s+(?:et\s*al\.?|(?:and|&)\s+\p{Lu}(?:[\p{L}'’\-]|\u{ad}\s*)+))?)\s+\(((?:19|20)\d{2}[a-z]?(?:,\s*[a-z]\b)*(?:,\s*(?:19|20)\d{2}[a-z]?)*)\)",
    )
});
static LEAD: LazyLock<Regex> = LazyLock::new(|| {
    re(
        r"(?i)^(?:see(?:\s+also)?|e\.\s?g\.,?|i\.\s?e\.,?|cf\.|for\s+example,?|for\s+instance,?|reviewed\s+in|as\s+in)\s+",
    )
});

/// Expand "3–5, 9" into [3, 4, 5, 9].
fn bracket_numbers(s: &str) -> Vec<u32> {
    let mut out = Vec::new();
    for part in s.split([',', ';']).flat_map(|p| p.split(" and ")) {
        let bounds: Vec<u32> = part
            .split(['-', '–'])
            .filter_map(|x| x.trim().parse().ok())
            .collect();
        match bounds.as_slice() {
            [a] => out.push(*a),
            [a, b] if b >= a && b - a <= 50 => out.extend(*a..=*b),
            _ => {}
        }
    }
    out
}

/// Entries of a numbered list for printed numbers (labels, or positions when there are none).
fn numbered(refs: &[Reference], nums: &[u32]) -> Vec<u32> {
    let labelled = refs.iter().any(|r| r.label.is_some());
    nums.iter()
        .filter_map(|&n| {
            if labelled {
                let label = n.to_string();
                refs.iter()
                    .find(|r| r.label.as_deref() == Some(label.as_str()))
                    .map(|r| r.index)
            } else {
                // `then`, not `then_some`: "[0]" would subtract before the test said no.
                (n >= 1 && (n as usize) <= refs.len()).then(|| n - 1)
            }
        })
        .collect()
}

/// Author–year citations inside one bracketed group: "(Smith et al., 2020a, b; Lee, 2019)".
fn group_entries(refs: &[Reference], inner: &str) -> (Vec<u32>, f32) {
    let mut entries = Vec::new();
    let mut sure: f32 = 1.0;
    for part in inner.split(';') {
        let part = LEAD.replace(part.trim(), "");
        for c in CITE.captures_iter(&part) {
            let phrase = c[1].replace('\u{ad}', "");
            let phrase = LEAD.replace(phrase.trim(), "").to_string();
            for y in YEAR_PART.captures_iter(&c[2]) {
                let mut suffixes: Vec<Option<String>> =
                    vec![y.get(2).map(|m| m.as_str().to_string())];
                for extra in y[3].split(',').map(str::trim).filter(|s| !s.is_empty()) {
                    suffixes.push(Some(extra.to_string()));
                }
                for s in suffixes {
                    if let Some((e, conf)) = entry_for(refs, &phrase, &y[1], s.as_deref()) {
                        if !entries.contains(&e) {
                            entries.push(e);
                        }
                        sure = sure.min(conf);
                    }
                }
            }
        }
    }
    (entries, sure)
}

/// Raised small numbers after a word ("emissions¹,²", "sector¹⁹⁻²¹"): runs of digits, commas and
/// dashes whose characters are smaller than the line's text and sit above its baseline. Units
/// ("m³", "yr⁻¹") and author and affiliation marks on the first page are left out.
#[allow(clippy::too_many_lines)] // one pass over each line's characters
fn superscripts(pt: &PageText, refs: &[Reference]) -> Vec<(u32, u32, Vec<u32>)> {
    let labelled: Vec<u32> = refs
        .iter()
        .filter_map(|r| r.label.as_deref().and_then(|l| l.parse().ok()))
        .collect();
    if labelled.len() < 3 {
        return Vec::new();
    }
    let max = labelled.iter().copied().max().unwrap_or(0);
    let chars: Vec<char> = pt.text.chars().collect();
    let mut out = Vec::new();
    for line in &pt.lines {
        let (s, e) = (line.start as usize, (line.end as usize).min(chars.len()));
        let letters: Vec<[f32; 4]> = (s..e)
            .filter(|&i| chars[i].is_alphabetic())
            .filter_map(|i| pt.boxes.get(i).copied().flatten())
            .collect();
        if letters.len() < 4 {
            continue;
        }
        let body = median(letters.iter().map(|b| b[3] - b[1]).collect());
        let base = median(letters.iter().map(|b| b[3]).collect());
        let small_raised = |i: usize| -> bool {
            let Some(b) = pt.boxes.get(i).copied().flatten() else {
                return false;
            };
            let h = b[3] - b[1];
            h < 0.82 * body && b[3] < base - 0.12 * body
        };
        let mut runs: Vec<(usize, usize)> = Vec::new();
        let mut i = s;
        while i < e {
            let c = chars[i];
            if c.is_ascii_digit() && small_raised(i) {
                let start = i;
                let mut end = i + 1;
                while end < e
                    && (chars[end].is_ascii_digit() || matches!(chars[end], ',' | '–' | '-' | '−'))
                    && (small_raised(end)
                        || matches!(chars[end], ',') && end + 1 < e && small_raised(end + 1))
                {
                    end += 1;
                }
                while end > start && matches!(chars[end - 1], ',' | '–' | '-' | '−') {
                    end -= 1;
                }
                runs.push((start, end));
                i = end.max(i + 1);
            } else {
                i += 1;
            }
        }
        let line_text: String = chars[s..e].iter().collect();
        // The author line of the first page: several marks between short names.
        let author_line = pt.page == 1
            && runs.len() >= 2
            && !line_text
                .split_whitespace()
                .any(|w| w.chars().count() >= 6 && w.chars().all(char::is_lowercase));
        if author_line {
            continue;
        }
        for (a, b) in runs {
            let before = if a > s { chars[a - 1] } else { '\n' };
            // Attached to the word before it: a mark after a space starts an affiliation.
            if a == s
                || !(before.is_alphabetic()
                    || matches!(
                        before,
                        '.' | ',' | ';' | ':' | ')' | ']' | '’' | '\'' | '"' | '”'
                    ))
            {
                continue;
            }
            // Units: m³, km², cm³, the minus of yr⁻¹.
            let word_before: String = chars[s..a]
                .iter()
                .rev()
                .take_while(|c| c.is_alphabetic())
                .collect::<String>()
                .chars()
                .rev()
                .collect();
            if matches!(
                word_before.as_str(),
                "m" | "km" | "cm" | "mm" | "s" | "ha" | "yr" | "kg" | "g" | "l" | "L"
            ) {
                continue;
            }
            if b < e && matches!(chars[b], '−' | '-') {
                continue;
            }
            let run: String = chars[a..b].iter().collect::<String>().replace('−', "-");
            let nums = bracket_numbers(&run);
            if nums.is_empty() || nums.iter().any(|&n| n == 0 || n > max) {
                continue;
            }
            let entries = numbered(refs, &nums);
            if entries.len() == nums.len() {
                out.push((
                    u32::try_from(a).unwrap_or(0),
                    u32::try_from(b).unwrap_or(0),
                    entries,
                ));
            }
        }
    }
    out
}

/// Citation markers on a page, linked to the reference list.
#[must_use]
#[allow(clippy::too_many_lines)] // one pass per marker style, in order
pub fn citation_markers(pt: &PageText, refs: &[Reference]) -> Vec<CitationMarker> {
    let text = &pt.text;
    let mut out: Vec<(u32, u32, CitationMarker)> = Vec::new();
    let mut push =
        |start: u32, end: u32, entries: Vec<u32>, style: MarkerStyle, confidence: f32| {
            if entries.is_empty() {
                return;
            }
            let shown: String = text
                .chars()
                .skip(start as usize)
                .take((end - start) as usize)
                .collect();
            out.push((
                start,
                end,
                CitationMarker {
                    text: shown
                        .replace(['\n', '\u{ad}'], " ")
                        .split_whitespace()
                        .collect::<Vec<_>>()
                        .join(" "),
                    quads: quads(pt, start, end),
                    entries,
                    style,
                    confidence,
                    review: None,
                },
            ));
        };
    if refs.is_empty() {
        return Vec::new();
    }
    for c in BRACKETS.captures_iter(text) {
        let Some(m) = c.get(0) else { continue };
        let entries = numbered(refs, &bracket_numbers(&c[1]));
        push(
            char_index(text, m.start()),
            char_index(text, m.end()),
            entries,
            MarkerStyle::Bracket,
            1.0,
        );
    }
    for c in REFS_WORD.captures_iter(text) {
        let Some(m) = c.get(0) else { continue };
        let entries = numbered(refs, &bracket_numbers(&c[1].replace("and", ",")));
        push(
            char_index(text, m.start()),
            char_index(text, m.end()),
            entries,
            MarkerStyle::Bracket,
            1.0,
        );
    }
    for (a, b, entries) in superscripts(pt, refs) {
        push(a, b, entries, MarkerStyle::Superscript, 1.0);
    }
    if refs.iter().all(|r| r.label.is_none()) || refs.iter().any(|r| r.label.is_none()) {
        for c in PAREN.captures_iter(text) {
            let Some(m) = c.get(0) else { continue };
            let inner = c[1].replace('\n', " ");
            let (entries, sure) = group_entries(refs, &inner);
            push(
                char_index(text, m.start()),
                char_index(text, m.end()),
                entries,
                MarkerStyle::AuthorYear,
                sure,
            );
        }
        for c in NARRATIVE.captures_iter(text) {
            let Some(m) = c.get(0) else { continue };
            let phrase = c[1]
                .replace('\n', " ")
                .replace("\u{ad} ", "")
                .replace('\u{ad}', "");
            let mut entries = Vec::new();
            let mut sure: f32 = 1.0;
            for y in YEAR_PART.captures_iter(&c[2]) {
                let mut suffixes = vec![y.get(2).map(|m| m.as_str().to_string())];
                suffixes.extend(
                    y[3].split(',')
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .map(|s| Some(s.to_string())),
                );
                for s in suffixes {
                    if let Some((e, conf)) = entry_for(refs, &phrase, &y[1], s.as_deref())
                        && !entries.contains(&e)
                    {
                        entries.push(e);
                        sure = sure.min(conf);
                    }
                }
            }
            push(
                char_index(text, m.start()),
                char_index(text, m.end()),
                entries,
                MarkerStyle::Narrative,
                sure,
            );
        }
    }
    // One marker per place: an earlier, wider one wins over one inside it.
    out.sort_by(|a, b| a.0.cmp(&b.0).then(b.1.cmp(&a.1)));
    let mut kept: Vec<(u32, u32, CitationMarker)> = Vec::new();
    for m in out {
        if kept.iter().any(|k| m.0 < k.1 && k.0 < m.1) {
            continue;
        }
        kept.push(m);
    }
    kept.into_iter().map(|(_, _, m)| m).collect()
}

/// The entry an internal link lands on: its page and height, then the entry whose year (and
/// surname) the linked words name when two columns put entries at the same height.
fn linked_entry(refs: &[Reference], page: u32, top: f32, words: &str) -> Option<u32> {
    let near: Vec<&Reference> = refs
        .iter()
        .filter(|r| r.page == page && top >= r.rect.y0 - 14.0 && top <= r.rect.y1 + 6.0)
        .collect();
    let words_f = fold(words);
    let named: Vec<&&Reference> = near
        .iter()
        .filter(|r| {
            r.year.as_deref().is_some_and(|y| words.contains(y))
                || r.authors.first().is_some_and(|a| {
                    let s = fold(a.split([',', ' ']).next().unwrap_or(a));
                    s.len() >= 3 && words_f.contains(&s)
                })
        })
        .collect();
    let numeric = !words.trim().is_empty()
        && words
            .trim()
            .chars()
            .all(|c| c.is_ascii_digit() || matches!(c, ',' | '–' | '-' | ' ' | '[' | ']'));
    let pick = if named.is_empty() {
        if !numeric {
            return None;
        }
        near.iter().collect::<Vec<_>>()
    } else {
        named
    };
    pick.into_iter()
        .min_by(|a, b| (a.rect.y0 - top).abs().total_cmp(&(b.rect.y0 - top).abs()))
        .map(|r| r.index)
}

/// The PDF's own links into the reference list: they confirm or correct the marker they cover,
/// and become markers where the text gave none (the blue "2017" of "Dale et al., 2017").
pub fn add_link_markers(
    pt: &PageText,
    links: &[Link],
    refs: &[Reference],
    markers: &mut Vec<CitationMarker>,
) {
    let Some(first_ref_page) = refs.iter().map(|r| r.page).min() else {
        return;
    };
    for l in links {
        let LinkTarget::Page {
            page,
            top: Some(top),
        } = l.target
        else {
            continue;
        };
        if page < first_ref_page || page == pt.page {
            continue;
        }
        let words = text_in(pt, &l.rect);
        let Some(entry) = linked_entry(refs, page, top, &words) else {
            continue;
        };
        let covers = |m: &CitationMarker| {
            m.quads.iter().any(|q| {
                let r = q.bounds();
                r.x0 < l.rect.x1 + 3.0
                    && l.rect.x0 < r.x1 + 3.0
                    && r.y0 < l.rect.y1 + 3.0
                    && l.rect.y0 < r.y1 + 3.0
            })
        };
        if let Some(m) = markers.iter_mut().find(|m| covers(m)) {
            // The PDF knows better than a guess between two entries of one name; a sure marker
            // stays as it is (a link's height can land on the entry beside it).
            if !m.entries.contains(&entry) && m.confidence < 1.0 && m.entries.len() == 1 {
                m.entries = vec![entry];
                m.confidence = 1.0;
            }
            continue;
        }
        if words.trim().is_empty() {
            continue;
        }
        markers.push(CitationMarker {
            text: words,
            quads: vec![ep_types::PageQuad::from_rect(&PageRect {
                page: pt.page,
                ..l.rect
            })],
            entries: vec![entry],
            style: MarkerStyle::Link,
            confidence: 1.0,
            review: None,
        });
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::super::testing::page;
    use super::*;

    fn nums(m: &Mention) -> Vec<(String, Option<String>, Option<Missing>)> {
        m.targets
            .iter()
            .map(|t| (t.number.clone(), t.panel.clone(), t.missing))
            .collect()
    }

    #[test]
    fn mentions_of_all_kinds() {
        let p = page(
            2,
            &[
                ("Figure 3: The caption itself.", 72.0, 300.0, 10.0),
                (
                    "As Fig. 3(b) and Figs. 2–4 show, Table 2 and Eq. (5) agree; see Section 4.2.",
                    72.0,
                    100.0,
                    10.0,
                ),
                (
                    "Equations (6) to (8) follow, as in Tables 1 and 3.",
                    72.0,
                    120.0,
                    10.0,
                ),
                ("شکل ۳ را ببینید", 72.0, 140.0, 10.0),
            ],
        );
        let m = mentions(&p);
        let got: Vec<(MentionKind, Vec<String>)> =
            m.iter().map(|x| (x.kind, x.numbers.clone())).collect();
        assert_eq!(
            got,
            vec![
                (MentionKind::Figure, vec!["3".into()]),
                (
                    MentionKind::Figure,
                    vec!["2".into(), "3".into(), "4".into()]
                ),
                (MentionKind::Table, vec!["2".into()]),
                (MentionKind::Equation, vec!["5".into()]),
                (MentionKind::Section, vec!["4.2".into()]),
                (
                    MentionKind::Equation,
                    vec!["6".into(), "7".into(), "8".into()]
                ),
                (MentionKind::Table, vec!["1".into(), "3".into()]),
                (MentionKind::Figure, vec!["3".into()]),
            ]
        );
        assert!(m.iter().all(|x| !x.quads.is_empty()));
        assert!(m[0].text.starts_with("Fig. 3"));
        assert_eq!(m[0].targets[0].panel.as_deref(), Some("b"));
    }

    #[test]
    fn panels_with_roman_parts_and_plural_without_a_dot() {
        let p = page(
            4,
            &[
                (
                    "tone (cf. Fig. 2A.i and Fig. 6A.i). At (cf.",
                    72.0,
                    100.0,
                    10.0,
                ),
                (
                    "Figs. 2B, 3, 6B, 3, and 13–16) and (cf. Figs 9–12). The",
                    72.0,
                    114.0,
                    10.0,
                ),
                ("Figs. 23–28).", 72.0, 128.0, 10.0),
            ],
        );
        let got: Vec<Vec<String>> = mentions(&p).iter().map(|m| m.numbers.clone()).collect();
        let v = |xs: &[&str]| xs.iter().map(|x| (*x).to_string()).collect::<Vec<_>>();
        assert_eq!(
            got,
            vec![
                v(&["2"]),
                v(&["6"]),
                v(&["2", "3", "6", "13", "14", "15", "16"]),
                v(&["9", "10", "11", "12"]),
                v(&["23", "24", "25", "26", "27", "28"])
            ]
        );
    }

    #[test]
    fn ranges_lists_panels_and_material_outside_the_pdf() {
        let p = page(
            4,
            &[
                (
                    "shown in Figures 4–7 and in Figs. 2B, 3 and 6B, 3 again.",
                    72.0,
                    100.0,
                    10.0,
                ),
                (
                    "forests (Figure S7) and Table S2, Supplementary Fig. 1 and",
                    72.0,
                    114.0,
                    10.0,
                ),
                (
                    "Supplementary Data 3; by Theorem 2 and Appendix B.2 with Algorithm 1.",
                    72.0,
                    128.0,
                    10.0,
                ),
                (
                    "FIGURE 1\u{2003}Sustainability indicators used",
                    72.0,
                    300.0,
                    10.0,
                ),
                ("TABLE 1 Policy scenarios", 72.0, 330.0, 10.0),
                ("Table 2", 72.0, 360.0, 10.0),
                ("Type and amount of wood", 72.0, 372.0, 10.0),
            ],
        );
        let m = mentions(&p);
        let n = |s: &str| (s.to_string(), None, None);
        assert_eq!(nums(&m[0]), vec![n("4"), n("5"), n("6"), n("7")]);
        assert_eq!(
            nums(&m[1]),
            vec![
                ("2".into(), Some("B".into()), None),
                n("3"),
                ("6".into(), Some("B".into()), None)
            ]
        );
        let sup = |s: &str| (s.to_string(), None, Some(Missing::Supplementary));
        assert_eq!(nums(&m[2]), vec![sup("S7")]);
        assert_eq!(nums(&m[3]), vec![sup("S2")]);
        assert_eq!(
            (m[4].kind, nums(&m[4])),
            (MentionKind::Figure, vec![sup("S1")])
        );
        assert_eq!(m[5].kind, MentionKind::Supplementary);
        assert_eq!(
            (m[6].kind, m[6].numbers.clone()),
            (MentionKind::Statement, vec!["2".to_string()])
        );
        assert_eq!(
            (m[7].kind, m[7].numbers.clone()),
            (MentionKind::Appendix, vec!["B.2".to_string()])
        );
        assert_eq!(m[8].kind, MentionKind::Algorithm);
        assert_eq!(m.len(), 9, "captions in capitals are not mentions: {m:#?}");
    }

    fn reference(
        index: u32,
        label: Option<&str>,
        text: &str,
        year: &str,
        suffix: Option<&str>,
    ) -> Reference {
        let author = text.split(". ").next().unwrap_or(text).to_string();
        Reference {
            index,
            label: label.map(str::to_string),
            text: text.into(),
            authors: author.split(", ").map(str::to_string).collect(),
            year: Some(year.into()),
            year_suffix: suffix.map(str::to_string),
            aliases: Vec::new(),
            title: None,
            doi: None,
            arxiv: None,
            url: None,
            page: 9,
            rect: PageRect {
                page: 9,
                x0: 0.0,
                y0: 100.0 + 20.0 * f32::from(u16::try_from(index).unwrap_or(0)),
                x1: 200.0,
                y1: 112.0 + 20.0 * f32::from(u16::try_from(index).unwrap_or(0)),
            },
        }
    }

    #[test]
    fn numeric_markers() {
        let refs: Vec<Reference> = (0..10)
            .map(|i| {
                reference(
                    i,
                    Some(&(i + 1).to_string()),
                    "Smith, X. (2020). A title.",
                    "2020",
                    None,
                )
            })
            .collect();
        let p = page(
            1,
            &[(
                "as shown [3–5, 9] and in [2], see refs 6–7.",
                72.0,
                100.0,
                10.0,
            )],
        );
        let m = citation_markers(&p, &refs);
        assert_eq!(m.len(), 3, "{m:#?}");
        assert_eq!(m[0].entries, vec![2, 3, 4, 8]);
        assert_eq!(m[1].entries, vec![1]);
        assert_eq!(m[2].entries, vec![5, 6]);
        assert!(m.iter().all(|x| x.style == MarkerStyle::Bracket));
    }

    #[test]
    fn a_zero_in_brackets_points_at_no_entry_of_an_unlabelled_list() {
        // An unlabelled list counts by position; "[0]" (as in "[0, 1]" ranges of a plot) is
        // no entry, and is skipped without a fault.
        let refs: Vec<Reference> = (0..3)
            .map(|i| reference(i, None, "Smith, X. (2020). A title.", "2020", None))
            .collect();
        let p = page(1, &[("on [0, 1] as in [2] and [0].", 72.0, 100.0, 10.0)]);
        let m = citation_markers(&p, &refs);
        assert!(m.iter().all(|x| x.entries.iter().all(|&e| e < 3)), "{m:#?}");
        assert!(m.iter().any(|x| x.entries == vec![1]), "{m:#?}");
    }

    #[test]
    #[allow(clippy::too_many_lines)] // ten entries and seven groups, spelled out
    fn author_year_groups_with_letters_organisations_and_second_authors() {
        let mut ec = reference(
            2,
            None,
            "Ec, 2021a. New EU Forest Strategy.",
            "2021",
            Some("a"),
        );
        ec.aliases = vec!["EC".into()];
        let mut ec2 = reference(
            3,
            None,
            "Ec, 2021b. The New European Bauhaus.",
            "2021",
            Some("b"),
        );
        ec2.aliases = vec!["EC".into()];
        let refs = vec![
            reference(
                0,
                None,
                "Favero, A., & Mendelsohn, R. (2014). Using markets.",
                "2014",
                None,
            ),
            reference(
                1,
                None,
                "Favero, A. E., & Massetti, E. (2014). Trade of woody biomass.",
                "2014",
                None,
            ),
            ec,
            ec2,
            reference(
                4,
                None,
                "Swedish University of Agricultural Sciences, 2023. Forest statistics.",
                "2023",
                None,
            ),
            reference(
                5,
                None,
                "Swedish Wood, 2023. Low-rise housing.",
                "2023",
                None,
            ),
            reference(
                6,
                None,
                "Ågren, G.I., Hyv\u{a8}onen, R., 2003. Changes in carbon.",
                "2003",
                None,
            ),
            reference(
                7,
                None,
                "Joos, F., Colin Prentice, I., 2001. A model.",
                "2001",
                None,
            ),
            reference(
                8,
                None,
                "Joos, F., Roth, R., 2013. Response functions.",
                "2013",
                None,
            ),
            reference(
                9,
                None,
                "Hurmekoski, E., Suuronen, J., 2022. Diversification.",
                "2022",
                None,
            ),
        ];
        let p = page(
            3,
            &[
                (
                    "as before (Cowie et al., 2021; Favero & Massetti, 2014). Then",
                    72.0,
                    100.0,
                    10.0,
                ),
                (
                    "(EC, 2021a, b) and (Swedish Wood, 2023) and (\u{c5}gren and Hyvonen, 2003)",
                    72.0,
                    114.0,
                    10.0,
                ),
                (
                    "and (Joos et al., 2001, 2013) with Hur\u{ad}",
                    72.0,
                    128.0,
                    10.0,
                ),
                (
                    "mekoski et al. (2022) and (see Favero and Mendelsohn, 2014).",
                    72.0,
                    142.0,
                    10.0,
                ),
            ],
        );
        let m = citation_markers(&p, &refs);
        let got: Vec<(MarkerStyle, Vec<u32>)> =
            m.iter().map(|x| (x.style, x.entries.clone())).collect();
        assert_eq!(
            got,
            vec![
                (MarkerStyle::AuthorYear, vec![1]),
                (MarkerStyle::AuthorYear, vec![2, 3]),
                (MarkerStyle::AuthorYear, vec![5]),
                (MarkerStyle::AuthorYear, vec![6]),
                (MarkerStyle::AuthorYear, vec![7, 8]),
                (MarkerStyle::Narrative, vec![9]),
                (MarkerStyle::AuthorYear, vec![0]),
            ],
            "{m:#?}"
        );
    }

    #[test]
    #[allow(clippy::many_single_char_names)] // places in one line of text
    fn raised_small_numbers_are_citations_but_units_and_affiliations_are_not() {
        let refs: Vec<Reference> = (0..30)
            .map(|i| {
                reference(
                    i,
                    Some(&(i + 1).to_string()),
                    "Smith, X. A title.",
                    "2020",
                    None,
                )
            })
            .collect();
        // "emissions1,2 and 9–11 at 5 m3 from" with the marks raised and small.
        let mut p = page(
            2,
            &[(
                "reduce emissions1,2 and sector9–11 of 5 m3 and USA. 3Dept",
                72.0,
                100.0,
                10.0,
            )],
        );
        let raise = |p: &mut PageText, from: usize, to: usize| {
            for b in p.boxes[from..to].iter_mut().flatten() {
                b[1] = 97.0;
                b[3] = 104.0;
            }
        };
        let t: Vec<char> = p.text.chars().collect();
        let at = |s: &str| {
            let hay: String = t.iter().collect();
            hay.find(s).map(|b| hay[..b].chars().count()).unwrap()
        };
        let e = at("1,2");
        raise(&mut p, e, e + 3);
        let s = at("9–11");
        raise(&mut p, s, s + 4);
        let u = at("3 and");
        raise(&mut p, u, u + 1);
        let a = at("3Dept");
        raise(&mut p, a, a + 1);
        let m = citation_markers(&p, &refs);
        let got: Vec<Vec<u32>> = m.iter().map(|x| x.entries.clone()).collect();
        assert_eq!(got, vec![vec![0, 1], vec![8, 9, 10]], "{m:#?}");
        assert!(m.iter().all(|x| x.style == MarkerStyle::Superscript));
    }

    #[test]
    fn the_pdfs_own_links_confirm_and_add_markers() {
        let refs = vec![
            reference(
                0,
                None,
                "Dale, V. H. (2017). How is wood used.",
                "2017",
                None,
            ),
            reference(1, None, "Dale, V. H. (2017). Another one.", "2017", None),
        ];
        let p = page(
            3,
            &[(
                "as reported (Dale, 2017) and in the 2017 survey",
                72.0,
                100.0,
                10.0,
            )],
        );
        let mut m = citation_markers(&p, &refs);
        assert_eq!(
            (m.len(), m[0].confidence < 1.0),
            (1, true),
            "two entries share the name"
        );
        let link = |x0: f32, x1: f32, top: f32| Link {
            rect: PageRect {
                page: 3,
                x0,
                y0: 100.0,
                x1,
                y1: 110.0,
            },
            target: LinkTarget::Page {
                page: 9,
                top: Some(top),
            },
        };
        // The PDF links "2017" inside the group to the second entry, and "2017" of "survey".
        let x_group = 72.0 + 6.0 * 19.0;
        let x_survey = 72.0 + 6.0 * 36.0;
        add_link_markers(
            &p,
            &[
                link(x_group, x_group + 24.0, 121.0),
                link(x_survey, x_survey + 24.0, 101.0),
            ],
            &refs,
            &mut m,
        );
        assert_eq!(m[0].entries, vec![1], "the link corrects a guess");
        assert_eq!(m.len(), 2);
        assert_eq!(
            (m[1].style, m[1].entries.clone()),
            (MarkerStyle::Link, vec![0])
        );
    }
}
