//! The reference list (P1.M4.TAB.3): found after a "References" heading, split into entries by
//! their printed labels ("[12]", "12.") or by hanging indent, and parsed for authors, year, title,
//! DOI, arXiv id and web address.

use std::sync::LazyLock;

use ep_document_contract::Reference;
use ep_types::PageRect;
use regex::Regex;

use super::Line;

fn re(s: &str) -> Regex {
    Regex::new(s).unwrap_or_else(|_| unreachable!())
}

static HEADING: LazyLock<Regex> = LazyLock::new(|| {
    re(
        r"(?i)^(?:\d+\.?\s+|[IVX]+\.\s+)?(references|bibliography|literature cited|works cited|reference list)$",
    )
});
/// Where the list ends: an appendix, or one of the end-matter headings journals print after it.
static END: LazyLock<Regex> = LazyLock::new(|| {
    re(
        r"^(?:Appendix\b|APPENDIX\b|[A-H]\.?\s+\p{Lu}[\w ]{2,60}$|(?i:supporting\s+information|supplementary(?:\s+(?:information|materials?|data))?|acknowledge?ments?|author\s+contributions?|competing\s+interests?|conflicts?\s+of\s+interest|declaration\s+of\s+competing|data\s+availability|funding(?:\s+information)?|additional\s+information|extended\s+data|how\s+to\s+cite|credit\s+authorship|orcid|peer\s+review\s+information|publisher['’]s\s+note|reprints\s+and\s+permissions)\b)",
    )
});
static BRACKET: LazyLock<Regex> = LazyLock::new(|| re(r"^\[([^\]]{1,12})\]\s*"));
static NUMBERED: LazyLock<Regex> = LazyLock::new(|| re(r"^(\d{1,3})\.\s+"));
static YEAR: LazyLock<Regex> = LazyLock::new(|| re(r"\b((?:19|20)\d{2})([a-z])?\b"));
/// A DOI cut at a line end: "10.1016/j." + "enbuild.2021.111604".
static DOI_BREAK: LazyLock<Regex> =
    LazyLock::new(|| re(r"(10\.\d{4,9}/\S*?[./\-_])\s+([A-Za-z0-9][^\s,;]*)"));
/// An acronym in brackets: "European Commission (EC)".
static ACRONYM: LazyLock<Regex> = LazyLock::new(|| re(r"\((\p{Lu}{2,10})\)"));
static DOI: LazyLock<Regex> = LazyLock::new(|| re(r"(?i)\b(10\.\d{4,9}/[^\s,;]+)"));
static ARXIV: LazyLock<Regex> =
    LazyLock::new(|| re(r"(?i)arxiv[:\s]*(?:abs/)?(\d{4}\.\d{4,5}(?:v\d+)?)"));
static URL: LazyLock<Regex> = LazyLock::new(|| re(r"https?://[^\s]+"));
static QUOTED: LazyLock<Regex> = LazyLock::new(|| re(r#"[“"]([^”"]{8,})[”"]"#));
static SURNAME_FIRST: LazyLock<Regex> = LazyLock::new(|| re(r"^\p{Lu}[\p{L}'’\-]+,\s+\p{Lu}"));
/// An entry by an organisation: "EC, 2021a.", "Swedish Forest Agency, 2022.", "FAO (2020).".
static ORG_FIRST: LazyLock<Regex> =
    LazyLock::new(|| re(r"^\p{Lu}[\p{L}&'’\-\s().]{0,80}?(?:,\s*|\s*\(\s*)(?:19|20)\d{2}[a-z]?\b"));

/// Where the reference list starts: the line after its heading.
fn start(pages: &[Vec<Line>]) -> Option<(usize, usize)> {
    let mut found = None;
    for (pi, lines) in pages.iter().enumerate() {
        for (li, l) in lines.iter().enumerate() {
            if HEADING.is_match(l.text.trim_end_matches(':').trim()) {
                // The last such heading wins (a table of contents may name it earlier).
                found = Some((pi, li + 1));
            }
        }
    }
    found
}

/// Lines of the reference list, in order, until the appendix.
fn list_lines(pages: &[Vec<Line>]) -> Vec<Line> {
    let Some((p0, l0)) = start(pages) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for (pi, lines) in pages.iter().enumerate().skip(p0) {
        let from = if pi == p0 { l0 } else { 0 };
        for l in &lines[from.min(lines.len())..] {
            if END.is_match(&l.text) && !out.is_empty() {
                return out;
            }
            out.push(l.clone());
        }
    }
    out
}

/// How entries begin.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Style {
    Bracket,
    Numbered,
    Hanging,
}

fn style(lines: &[Line]) -> Style {
    let n = lines.len().max(1);
    let bracket = lines.iter().filter(|l| BRACKET.is_match(&l.text)).count();
    let numbered = lines.iter().filter(|l| NUMBERED.is_match(&l.text)).count();
    if bracket * 6 >= n {
        Style::Bracket
    } else if numbered * 6 >= n {
        Style::Numbered
    } else {
        Style::Hanging
    }
}

/// Whether a line starts a new entry.
fn starts(style: Style, l: &Line, prev: Option<&Line>, left: f32) -> bool {
    match style {
        Style::Bracket => BRACKET.is_match(&l.text),
        Style::Numbered => NUMBERED.is_match(&l.text),
        Style::Hanging => {
            let Some(p) = prev else { return true };
            // A new column or page, or back at the left edge after an indented line.
            if l.page != p.page || l.rect.y0 < p.rect.y0 - 1.0 {
                return SURNAME_FIRST.is_match(&l.text)
                    || ORG_FIRST.is_match(&l.text)
                    || l.rect.x0 <= left + 2.0;
            }
            let outdent = l.rect.x0 < p.rect.x0 - 3.0;
            let at_left = (l.rect.x0 - left).abs() < 2.5;
            outdent
                || (at_left
                    && p.text.trim_end().ends_with('.')
                    && (SURNAME_FIRST.is_match(&l.text) || ORG_FIRST.is_match(&l.text)))
        }
    }
}

/// Parse the reference list of a paper. `pages` are the lines of every page.
#[must_use]
pub fn references(pages: &[Vec<Line>]) -> Vec<Reference> {
    let lines = list_lines(pages);
    if lines.is_empty() {
        return Vec::new();
    }
    let st = style(&lines);
    let mut groups: Vec<Vec<Line>> = Vec::new();
    for (i, l) in lines.iter().enumerate() {
        // Left edge of the column this line is in (lines in the same column share it).
        let left = lines
            .iter()
            .filter(|o| o.page == l.page && (o.rect.x0 - l.rect.x0).abs() < 40.0)
            .map(|o| o.rect.x0)
            .fold(f32::INFINITY, f32::min);
        // The line before, or the first piece of it when the text split one line in two
        // (so the second piece does not make the next line look outdented).
        let prev = i.checked_sub(1).and_then(|j| lines.get(j)).map(|p| {
            lines[..i]
                .iter()
                .rev()
                .take(4)
                .filter(|o| {
                    o.page == p.page
                        && (o.rect.y0 - p.rect.y0).abs() < 2.0
                        && o.rect.x0 < p.rect.x0
                        && p.rect.x0 - o.rect.x1 < 40.0
                })
                .min_by(|a, b| a.rect.x0.total_cmp(&b.rect.x0))
                .unwrap_or(p)
        });
        if groups.is_empty() || starts(st, l, prev, left) {
            groups.push(vec![l.clone()]);
        } else if let Some(g) = groups.last_mut() {
            g.push(l.clone());
        }
    }
    groups
        .into_iter()
        .filter(|g| g.iter().map(|l| l.text.len()).sum::<usize>() > 15)
        .enumerate()
        .map(|(i, g)| entry(u32::try_from(i).unwrap_or(u32::MAX), &g, st))
        .collect()
}

/// Accent marks a PDF can print as glyphs of their own ("Sirok ˇ y" for "Široký").
const LOOSE_MARKS: &[char] = &[
    '\u{b4}', '\u{2c7}', '\u{a8}', '`', '\u{2dc}', '\u{2c6}', '\u{2da}', '\u{b8}', '\u{2d8}',
    '\u{2d9}', '\u{2dd}', '\u{af}',
];

/// Second halves of words that keep their hyphen when cut at a line end ("data-" + "driven").
const COMPOUND_TAILS: &[&str] = &[
    "aware",
    "based",
    "constrained",
    "dependent",
    "driven",
    "free",
    "informed",
    "level",
    "like",
    "order",
    "scale",
    "specific",
    "step",
    "time",
    "type",
    "wise",
];

/// Text with its loose accent marks taken out. A mark touching a letter, or between a letter
/// and a piece of one letter, joins the two ("Zˇ a´cekov ˇ a" → "Zacekova"); any other mark is
/// dropped with a space beside it. A dotless i ("C´ıgler") becomes i.
fn mend_marks(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if !LOOSE_MARKS.contains(&c) {
            out.push(if c == '\u{131}' { 'i' } else { c });
            i += 1;
            continue;
        }
        let space_left = out.ends_with(' ');
        let left: String = out
            .trim_end()
            .chars()
            .rev()
            .take_while(|ch| ch.is_alphabetic())
            .collect();
        let mut j = i + 1;
        while j < chars.len() && chars[j] == ' ' {
            j += 1;
        }
        let space_right = j > i + 1;
        let right = chars[j..]
            .iter()
            .take_while(|ch| ch.is_alphabetic() || **ch == '\u{131}')
            .count();
        let touching = (!space_left && !left.is_empty()) || (!space_right && right > 0);
        if !left.is_empty() && right > 0 && (touching || left.chars().count() == 1 || right == 1) {
            // One word: no space on either side.
            let kept = out.trim_end().len();
            out.truncate(kept);
            i = j;
        } else {
            // Not part of a word: the mark goes, and one of the spaces around it.
            i = if space_left && space_right { j } else { i + 1 };
        }
    }
    out
}

fn join(lines: &[Line]) -> String {
    let mut out = String::new();
    for l in lines {
        let mended = mend_marks(l.text.trim());
        let t = mended.trim();
        let tail: String = t
            .chars()
            .take_while(|c| c.is_alphabetic())
            .collect::<String>()
            .to_lowercase();
        if out.ends_with('\u{ad}')
            || out.ends_with('-')
                && !out.ends_with(" -")
                && t.starts_with(char::is_lowercase)
                && !COMPOUND_TAILS.contains(&tail.as_str())
        {
            out.pop();
        } else if out.ends_with('-') && t.starts_with(char::is_lowercase) {
            // "data-" + "driven": the hyphen stays and nothing comes between.
        } else if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(t);
    }
    out.replace('\u{ad}', "")
}

fn entry(index: u32, g: &[Line], st: Style) -> Reference {
    let mut text = join(g);
    let mut label = None;
    if st == Style::Bracket
        && let Some(c) = BRACKET.captures(&text)
    {
        label = Some(c[1].trim().to_string());
        text = text[c[0].len()..].to_string();
    } else if st == Style::Numbered
        && let Some(c) = NUMBERED.captures(&text)
    {
        label = Some(c[1].to_string());
        text = text[c[0].len()..].to_string();
    }
    let first = &g[0];
    let rect = g
        .iter()
        .filter(|l| l.page == first.page)
        .fold(first.rect, |r, l| r.union(&l.rect));
    // The year, read where no arXiv number or DOI is ("arXiv:1912.01603 (2019)" is 2019).
    let plain = ARXIV
        .replace_all(&DOI.replace_all(&text, " "), " ")
        .into_owned();
    let years = YEAR.captures(&plain);
    let year = years.as_ref().map(|c| c[1].to_string());
    let year_suffix = years
        .as_ref()
        .and_then(|c| c.get(2))
        .map(|m| m.as_str().to_string());
    // A DOI broken over two lines: join the piece on the next line, unless that is a new word
    // ("URL", "Available", "http…") or, after a full stop, has no digits, dots or slashes.
    let joined = DOI_BREAK.replace_all(&text, |c: &regex::Captures| {
        let next = &c[2];
        let word = next.to_lowercase();
        let new_word = [
            "url",
            "http",
            "doi",
            "available",
            "accessed",
            "retrieved",
            "arxiv",
            "pmid",
            "issn",
            "isbn",
        ]
        .iter()
        .any(|w| word.starts_with(w));
        let doi_like = next
            .trim_end_matches(['.', ')'])
            .contains(|ch: char| ch.is_ascii_digit() || ch == '.' || ch == '/');
        let after_stop = c[1].ends_with('.') && !doi_like;
        if new_word || after_stop {
            format!("{} {next}", &c[1])
        } else {
            format!("{}{next}", &c[1])
        }
    });
    let doi = DOI
        .captures(&joined)
        .map(|c| c[1].trim_end_matches(['.', ')']).to_lowercase());
    let arxiv = ARXIV.captures(&text).map(|c| c[1].to_string());
    let url = URL
        .find(&text)
        .map(|m| m.as_str().trim_end_matches(['.', ')', ',']).to_string());
    let (authors, title) = authors_title(&text);
    let aliases = aliases(&text, &authors);
    Reference {
        index,
        label,
        text,
        authors,
        year,
        year_suffix,
        aliases,
        title,
        doi,
        arxiv,
        url,
        page: first.page,
        rect: PageRect {
            page: first.page,
            ..rect
        },
    }
}

/// Other names an entry is cited by. An organisation as author is cited by its acronym: "EC,
/// 2021a." (printed in small capitals, so the text may read "Ec"), "European Commission (EC)",
/// "Swedish Forest Agency" → "SFA". The first author's surname as printed is always one.
fn aliases(text: &str, authors: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut add = |s: &str| {
        let s = s.trim().trim_matches(|c: char| !c.is_alphanumeric());
        if s.chars().count() >= 2 && !out.iter().any(|o| o == s) {
            out.push(s.to_string());
        }
    };
    // The author part: up to the year or the first ". ".
    let head_end = YEAR
        .find(text)
        .map_or(text.len().min(120), |m| m.start())
        .min(text.find(". ").map_or(usize::MAX, |i| i + 1));
    let head = text[..head_end].trim().trim_end_matches(['(', ',', ' ']);
    if let Some(first) = authors.first() {
        add(first.split(',').next().unwrap_or(first));
    }
    for c in ACRONYM.captures_iter(head) {
        add(&c[1]);
    }
    // An organisation: no initials ("Smith, J.") in the author part.
    let person = Regex::new(r"\p{Lu}\.\s?(?:\p{Lu}\.)?").is_ok_and(|r| r.is_match(head));
    if !person && !head.is_empty() {
        let name = head.split(',').next().unwrap_or(head).trim();
        let words: Vec<&str> = name.split_whitespace().collect();
        if words.len() == 1 && words[0].chars().count() <= 10 {
            // "Ec" / "EC" / "SCB": cited in capitals.
            add(&words[0].to_uppercase());
            add(words[0]);
        } else if words.len() >= 2 {
            add(name);
            let initials: String = words
                .iter()
                .filter(|w| w.chars().next().is_some_and(char::is_uppercase))
                .filter_map(|w| w.chars().next())
                .collect();
            if initials.chars().count() >= 2 {
                add(&initials);
            }
        }
    }
    out
}

/// Authors and title, by the two common shapes:
/// "A. Smith, B. Lee, Title of the paper, Journal 3 (2020)" and
/// "Smith, A., & Lee, B. (2020). Title of the paper. Journal".
fn authors_title(text: &str) -> (Vec<String>, Option<String>) {
    // Author–year: authors before "(2020)", title after it.
    static PAREN_YEAR: LazyLock<Regex> =
        LazyLock::new(|| re(r"\(\s*((?:19|20)\d{2})[a-z]?\s*\)\.?"));
    // Only when everything before the year reads like a list of names (no long segment).
    if let Some(m) = PAREN_YEAR.find(text)
        && m.start() > 3
        && text[..m.start()]
            .split(',')
            .all(|seg| seg.split_whitespace().count() <= 4)
    {
        let rest = text[m.end()..].trim();
        let title = rest
            .split(". ")
            .next()
            .map(|t| t.trim().trim_end_matches('.').to_string())
            .filter(|t| t.len() > 3);
        // Nothing after the year ("…, Title, arXiv:1804.03599 (2018)."): the comma style below.
        if title.is_some() {
            let authors = split_authors(text[..m.start()].trim().trim_end_matches(','));
            return (authors, title);
        }
    }
    // Comma style: authors are the leading segments that look like names; the title is the first
    // longer segment (quoted titles win).
    let quoted = QUOTED
        .captures(text)
        .map(|c| c[1].trim().trim_end_matches(',').to_string());
    let mut authors = Vec::new();
    let mut title = None;
    for seg in text
        .split([',', '.'])
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        let words = seg.split_whitespace().count();
        // A group as author: "The PyTorch Lightning team".
        let group = words <= 6
            && seg.split_whitespace().last().is_some_and(|w| {
                matches!(
                    w.to_lowercase().as_str(),
                    "team" | "consortium" | "collaboration" | "group" | "contributors"
                )
            });
        let namey = group
            || words <= 4
                && seg.split_whitespace().all(|w| {
                    w.starts_with(|c: char| c.is_uppercase()) || NAME_PARTICLES.contains(&w)
                });
        if title.is_none() && namey && quoted.as_ref().is_none_or(|q| !q.contains(seg)) {
            let seg = seg
                .trim_start_matches("and ")
                .trim_start_matches("& ")
                .to_string();
            if !seg.is_empty() {
                authors.push(seg);
            }
            continue;
        }
        if words >= 3 {
            title = Some(seg.to_string());
            break;
        }
    }
    // Initials split by '.' became separate segments: rejoin "A" "Smith" → "A Smith".
    let mut joined: Vec<String> = Vec::new();
    for a in authors {
        if let Some(last) = joined.last_mut()
            && last.split_whitespace().all(|w| w.chars().count() == 1)
        {
            last.push(' ');
            last.push_str(&a);
        } else {
            joined.push(a);
        }
    }
    if quoted.is_none() {
        title_takes_back(&mut joined, &mut title);
    }
    (joined, quoted.or(title))
}

/// Small words inside a name: "G. van den Driessche", "J. M. da Silva".
const NAME_PARTICLES: &[&str] = &[
    "and", "&", "van", "de", "den", "der", "von", "da", "di", "du", "del", "dos", "la", "le",
    "ter", "ten", "et", "al",
];

/// A comma-style title that starts small was cut at a comma inside it
/// ("Mastering Atari, Go, chess and shogi…"): the trailing "authors" that are no person
/// (no initial, not a team) belong to it.
fn title_takes_back(joined: &mut Vec<String>, title: &mut Option<String>) {
    if let Some(t) = title.as_mut()
        && t.starts_with(char::is_lowercase)
    {
        let mut front: Vec<String> = Vec::new();
        while joined.len() > 1
            && joined.last().is_some_and(|a| {
                !a.split_whitespace().any(|w| w.chars().count() == 1)
                    && !a.to_lowercase().ends_with(" team")
            })
        {
            front.push(joined.pop().unwrap_or_default());
        }
        if !front.is_empty() {
            front.reverse();
            *t = format!("{}, {t}", front.join(", "));
        }
    }
}

fn split_authors(s: &str) -> Vec<String> {
    // "Smith, A., Lee, B., & Kim, C." → ["Smith, A.", "Lee, B.", "Kim, C."]
    let s = s
        .replace(", &", ",")
        .replace(" & ", ", ")
        .replace(", and ", ", ")
        .replace(" and ", ", ");
    let parts: Vec<&str> = s
        .split(", ")
        .map(str::trim)
        .filter(|p| !p.is_empty())
        .collect();
    let mut out: Vec<String> = Vec::new();
    let mut i = 0;
    while i < parts.len() {
        let p = parts[i];
        let next_is_initials = parts.get(i + 1).is_some_and(|n| {
            n.chars().filter(|c| c.is_alphabetic()).count() <= 4 && n.contains('.')
        });
        if next_is_initials {
            out.push(format!("{p}, {}", parts[i + 1]));
            i += 2;
        } else {
            out.push(p.to_string());
            i += 1;
        }
    }
    out
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::super::{lines, testing::page};
    use super::*;

    #[test]
    fn bracketed_list_with_wrapped_lines() {
        let p = page(
            9,
            &[
                ("5 Conclusion", 72.0, 60.0, 11.0),
                ("We conclude things.", 72.0, 80.0, 10.0),
                ("References", 72.0, 120.0, 11.0),
                (
                    "[1] A. Smith, B. Lee, Physics informed neural networks for control,",
                    72.0,
                    140.0,
                    10.0,
                ),
                (
                    "Applied Energy 300 (2021) 117. doi:10.1016/j.apenergy.2021.117.",
                    84.0,
                    152.0,
                    10.0,
                ),
                (
                    "[2] C. Doe, A second paper about buildings, arXiv:2111.12066v2 (2022).",
                    72.0,
                    166.0,
                    10.0,
                ),
            ],
        );
        let r = references(&[lines(&p)]);
        assert_eq!(r.len(), 2);
        assert_eq!(r[0].label.as_deref(), Some("1"));
        assert_eq!(r[0].year.as_deref(), Some("2021"));
        assert_eq!(r[0].doi.as_deref(), Some("10.1016/j.apenergy.2021.117"));
        assert_eq!(r[0].authors, vec!["A Smith", "B Lee"]);
        assert_eq!(
            r[0].title.as_deref(),
            Some("Physics informed neural networks for control")
        );
        assert_eq!(r[1].arxiv.as_deref(), Some("2111.12066v2"));
        assert_eq!(r[1].page, 9);
    }

    #[test]
    fn loose_accents_line_breaks_arxiv_years_and_teams_are_read_right() {
        // As a PDF of the thermal-PINN paper prints them: accents as glyphs of their own, a word
        // cut at a line end with an accent at the start of the next line.
        let p = page(
            14,
            &[
                ("References", 72.0, 100.0, 11.0),
                (
                    "[1] J. Sirok \u{2c7} y, F. Oldewurtel, J. Cigler, S. Pr ` \u{b4}\u{131}vara, Experimental",
                    72.0,
                    120.0,
                    10.0,
                ),
                (
                    "analysis of model predictive control for an energy efficient building heating system, Applied energy 88 (2011) 3079\u{2013}3087.",
                    84.0,
                    132.0,
                    10.0,
                ),
                (
                    "[2] J. C\u{b4}\u{131}gler, D. Gyalistras, J. Siroky, V. Tiet, L. Ferkl, Beyond the-",
                    72.0,
                    146.0,
                    10.0,
                ),
                (
                    "\u{2c7} ory: the challenge of implementing model predictive control in buildings, in: Proceedings of 11th REHVA World Congress, 2013.",
                    84.0,
                    158.0,
                    10.0,
                ),
                (
                    "[3] D. Hafner, T. Lillicrap, J. Ba, M. Norouzi, Dream to control: Learning behaviors by latent imagination, arXiv preprint arXiv:1912.01603 (2019).",
                    72.0,
                    172.0,
                    10.0,
                ),
                (
                    "[4] W. Falcon, The PyTorch Lightning team, PyTorch Lightning (3 2019). doi:10.5281/zenodo.3828935.",
                    72.0,
                    186.0,
                    10.0,
                ),
                (
                    "[5] T. Q. Pean, J. Salom, R. Costa-Castell \u{b4} o, Control of heat pumps, Energy 1 (2019) 1.",
                    72.0,
                    200.0,
                    10.0,
                ),
                (
                    "[6] D. Silver, G. van den Driessche, Mastering Atari, Go, chess and shogi by planning with a learned model, Nature 588 (2020) 604.",
                    72.0,
                    214.0,
                    10.0,
                ),
                (
                    "[7] C. P. Burgess, A. Lerchner, Understanding disentangling in βvae, arXiv preprint arXiv:1804.03599 (2018).",
                    72.0,
                    228.0,
                    10.0,
                ),
            ],
        );
        let r = references(&[lines(&p)]);
        assert_eq!(r.len(), 7, "{r:#?}");
        assert_eq!(r[0].authors[0], "J Siroky");
        assert_eq!(r[0].authors[3], "S Privara");
        assert!(
            r[0].title
                .as_deref()
                .is_some_and(|t| t.starts_with("Experimental analysis of model predictive")),
            "{:?}",
            r[0].title
        );
        assert_eq!(r[1].authors[0], "J Cigler");
        assert!(
            r[1].text.contains("Beyond theory: the challenge"),
            "{}",
            r[1].text
        );
        assert_eq!(r[2].year.as_deref(), Some("2019"));
        assert_eq!(r[3].authors, vec!["W Falcon", "The PyTorch Lightning team"]);
        assert_eq!(r[3].title.as_deref(), Some("PyTorch Lightning (3 2019)"));
        assert!(
            r[4].authors[2].ends_with("Costa-Castello"),
            "{:?}",
            r[4].authors
        );
        assert_eq!(
            r[5].authors.last().map(String::as_str),
            Some("G van den Driessche")
        );
        assert_eq!(
            r[5].title.as_deref(),
            Some("Mastering Atari, Go, chess and shogi by planning with a learned model")
        );
        assert_eq!(
            r[6].title.as_deref(),
            Some("Understanding disentangling in βvae")
        );
        assert_eq!(r[6].year.as_deref(), Some("2018"));
    }

    #[test]
    fn a_hyphen_at_a_line_end_is_kept_before_the_second_half_of_a_compound() {
        let p = page(
            3,
            &[
                ("References", 72.0, 100.0, 11.0),
                ("[1] A. Smith, A study of data-", 72.0, 120.0, 10.0),
                ("driven predic-", 84.0, 132.0, 10.0),
                ("tive control, Energy 1 (2020) 1.", 84.0, 144.0, 10.0),
            ],
        );
        let r = references(&[lines(&p)]);
        assert_eq!(
            r[0].title.as_deref(),
            Some("A study of data-driven predictive control")
        );
    }

    #[test]
    fn a_first_line_split_in_two_does_not_start_an_entry_below_it() {
        // "Leskinen, P., …" is one printed line that the text gives as two pieces; the indented
        // line after it continues the entry.
        let p = page(
            9,
            &[
                ("References", 72.0, 100.0, 11.0),
                ("Leskinen, P., Cardellini, G.,", 72.0, 120.0, 10.0),
                ("Gonzalez-Garcia, S., Hurmekoski, E.,", 260.0, 120.0, 10.0),
                (
                    "et al., 2018. Substitution Effects of Wood-Based Products.",
                    84.0,
                    132.0,
                    10.0,
                ),
                (
                    "Lewis, S., 2019. Another title here. Journal of Things.",
                    72.0,
                    146.0,
                    10.0,
                ),
            ],
        );
        let r = references(&[lines(&p)]);
        assert_eq!(r.len(), 2, "{r:#?}");
        assert!(
            r[0].text.contains("Substitution Effects"),
            "{:?}",
            r[0].text
        );
    }

    #[test]
    fn author_year_list_with_hanging_indent() {
        let p = page(
            3,
            &[
                ("References", 72.0, 100.0, 11.0),
                (
                    "Smith, A., & Lee, B. (2020). Learning thermal models of buildings. Energy and",
                    72.0,
                    120.0,
                    10.0,
                ),
                ("Buildings, 12, 1–10.", 84.0, 132.0, 10.0),
                (
                    "Zhang, C. (2019). Another title here. Journal of Things.",
                    72.0,
                    146.0,
                    10.0,
                ),
            ],
        );
        let r = references(&[lines(&p)]);
        assert_eq!(r.len(), 2, "{r:#?}");
        assert_eq!(r[0].authors, vec!["Smith, A.", "Lee, B."]);
        assert_eq!(
            r[0].title.as_deref(),
            Some("Learning thermal models of buildings")
        );
        assert_eq!(r[1].year.as_deref(), Some("2019"));
        assert!(r[0].label.is_none());
    }

    #[test]
    fn no_heading_no_references() {
        let p = page(1, &[("Just text", 72.0, 100.0, 10.0)]);
        assert_eq!(
            references(&[lines(&p)]),
            [] as [ep_document_contract::Reference; 0]
        );
    }

    #[test]
    fn end_matter_year_letters_organisations_and_broken_dois() {
        let p = page(
            10,
            &[
                ("References", 72.0, 100.0, 11.0),
                (
                    "Ec, 2021a. New EU Forest Strategy for 2030. Brussels.",
                    72.0,
                    120.0,
                    10.0,
                ),
                (
                    "Ec, 2021b. The New European Bauhaus. Brussels.",
                    72.0,
                    134.0,
                    10.0,
                ),
                (
                    "European Commission (JRC), 2020. Wood flows in Europe. Ispra.",
                    72.0,
                    148.0,
                    10.0,
                ),
                (
                    "Swedish Forest Agency, 2022. Gross felled volume. Jönköping.",
                    72.0,
                    162.0,
                    10.0,
                ),
                (
                    "Andersen, J.H., 2022. Comparative life cycle. https://doi.org/10.1016/j.",
                    72.0,
                    176.0,
                    10.0,
                ),
                ("enbuild.2021.111604.", 84.0, 188.0, 10.0),
                ("SUPPORTING INFORMATION", 72.0, 210.0, 10.0),
                (
                    "Additional supporting information can be found online.",
                    72.0,
                    224.0,
                    10.0,
                ),
            ],
        );
        let r = references(&[lines(&p)]);
        assert_eq!(r.len(), 5, "{r:#?}");
        assert_eq!(
            (r[0].year.as_deref(), r[0].year_suffix.as_deref()),
            (Some("2021"), Some("a"))
        );
        assert_eq!(r[1].year_suffix.as_deref(), Some("b"));
        assert!(r[0].aliases.iter().any(|a| a == "EC"), "{:?}", r[0].aliases);
        assert!(
            r[2].aliases.iter().any(|a| a == "JRC"),
            "{:?}",
            r[2].aliases
        );
        assert!(
            r[3].aliases.iter().any(|a| a == "SFA"),
            "{:?}",
            r[3].aliases
        );
        assert_eq!(r[4].doi.as_deref(), Some("10.1016/j.enbuild.2021.111604"));
        assert!(
            r[4].aliases.iter().all(|a| a != "AJH"),
            "a person is not an organisation"
        );
    }
}
