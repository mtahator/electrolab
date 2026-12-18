//! Finding a quote in the paper's own text and its exact lines on the page (KNO.4).
//!
//! Both sides are reduced to their letters and digits (NFKC, lower case): ligatures, quotes,
//! dashes, soft hyphens, words broken at a line end and white space no longer matter. Every kept
//! character remembers where it came from, so the place found maps back to the page's boxes.

use ep_types::{PagePoint, PageQuad};
use unicode_normalization::UnicodeNormalization;

/// The text of one page with a box per character (as `document.text` gives it).
#[derive(Debug, Clone, Copy)]
pub struct PageChars<'a> {
    /// 1-based page.
    pub page: u32,
    /// The characters.
    pub text: &'a str,
    /// One box per character, `None` for generated ones.
    pub boxes: &'a [Option<[f32; 4]>],
}

/// Share of a quote's words that must be found when it is not there word for word.
pub const LEAST: f32 = 0.85;
/// How far apart (in kept characters) runs of the same quote may lie.
const GAP: usize = 400;

/// Where a quote was found: characters `[start, end)` of each page it covers.
#[derive(Debug, Clone, PartialEq)]
pub struct Found {
    /// `(page index in the input, first char, end char)`, in order.
    pub spans: Vec<(usize, usize, usize)>,
    /// Word for word.
    pub exact: bool,
    /// Share of the quote's words found.
    pub score: f32,
}

/// Letters and digits of `s`, lower case, after NFKC.
#[must_use]
pub fn reduce(s: &str) -> String {
    s.nfkc()
        .flat_map(char::to_lowercase)
        .filter(|c| c.is_alphanumeric())
        .collect()
}

/// The pages reduced, with where each kept character came from: `(page index, char index)`.
struct Stream {
    text: Vec<char>,
    from: Vec<(usize, usize)>,
}

impl Stream {
    fn new(pages: &[PageChars<'_>]) -> Self {
        let mut text = vec![];
        let mut from = vec![];
        for (pi, p) in pages.iter().enumerate() {
            for (ci, c) in p.text.chars().enumerate() {
                let mut buf = [0u8; 4];
                for k in c.encode_utf8(&mut buf).nfkc().flat_map(char::to_lowercase) {
                    if k.is_alphanumeric() {
                        text.push(k);
                        from.push((pi, ci));
                    }
                }
            }
        }
        Self { text, from }
    }

    /// Every place `needle` stands in `[lo, hi)`.
    fn all(&self, needle: &[char], lo: usize, hi: usize) -> Vec<usize> {
        let hi = hi.min(self.text.len());
        if needle.is_empty() || hi < lo + needle.len() {
            return vec![];
        }
        let first = needle[0];
        (lo..=hi - needle.len())
            .filter(|&i| self.text[i] == first && self.text[i..i + needle.len()] == *needle)
            .collect()
    }
}

/// Find `quote` in `pages`; when it stands in several places, the one nearest to page `near`.
#[must_use]
pub fn locate(pages: &[PageChars<'_>], quote: &str, near: Option<u32>) -> Option<Found> {
    let words: Vec<Vec<char>> = quote
        .split_whitespace()
        .map(|w| reduce(w).chars().collect::<Vec<_>>())
        .filter(|w| !w.is_empty())
        .collect();
    if words.is_empty() {
        return None;
    }
    let s = Stream::new(pages);
    let distance = |at: usize| -> u32 {
        let page = pages[s.from[at].0].page;
        near.map_or(0, |n| page.abs_diff(n))
    };
    let whole: Vec<char> = words.concat();
    if let Some(at) = s
        .all(&whole, 0, s.text.len())
        .into_iter()
        .min_by_key(|&at| (distance(at), at))
    {
        return Some(Found {
            spans: spans(&s, at, at + whole.len()),
            exact: true,
            score: 1.0,
        });
    }
    // Not word for word: runs of its words in order, close together.
    let mut best: Option<(usize, usize, usize)> = None; // (covered words, start, end)
    for at in candidates(&s, &words) {
        let mut covered = vec![];
        runs(
            &s,
            &words,
            0,
            words.len(),
            at.saturating_sub(GAP),
            (at + whole.len() + GAP).min(s.text.len()),
            &mut covered,
        );
        let n: usize = covered.iter().map(|r| r.2).sum();
        if n == 0 {
            continue;
        }
        let lo = covered.iter().map(|r| r.0).min().unwrap_or(0);
        let hi = covered.iter().map(|r| r.1).max().unwrap_or(0);
        if best.is_none_or(|b| n > b.0 || (n == b.0 && distance(lo) < distance(b.1))) {
            best = Some((n, lo, hi));
        }
    }
    let (n, lo, hi) = best?;
    #[allow(clippy::cast_precision_loss)]
    let score = n as f32 / words.len() as f32;
    (score >= LEAST).then(|| Found {
        spans: spans(&s, lo, hi),
        exact: false,
        score,
    })
}

/// Starts worth trying: where the longest of the first few words stands.
fn candidates(s: &Stream, words: &[Vec<char>]) -> Vec<usize> {
    let mut out = vec![];
    // Words near the start, the middle and the end anchor the search; long words are rare.
    let picks = [0, words.len() / 2, words.len() - 1];
    for &i in &picks {
        let w = &words[i];
        if w.len() < 4 {
            continue;
        }
        let before: usize = words[..i].iter().map(Vec::len).sum();
        for at in s.all(w, 0, s.text.len()).into_iter().take(50) {
            out.push(at.saturating_sub(before));
        }
    }
    out.sort_unstable();
    out.dedup();
    out
}

/// The longest run of `words[a..b]` standing together within `[lo, hi)`, then the same for the
/// words before it (before the run) and after it (after the run).
#[allow(clippy::too_many_arguments)]
fn runs(
    s: &Stream,
    words: &[Vec<char>],
    a: usize,
    b: usize,
    lo: usize,
    hi: usize,
    out: &mut Vec<(usize, usize, usize)>,
) {
    if a >= b || lo >= hi {
        return;
    }
    // Longest first: from all words down to one.
    for len in (1..=b - a).rev() {
        for i in a..=b - len {
            let needle: Vec<char> = words[i..i + len].concat();
            // A single short word is no evidence.
            if len == 1 && needle.len() < 4 {
                continue;
            }
            if let Some(&at) = s.all(&needle, lo, hi).first() {
                out.push((at, at + needle.len(), len));
                runs(s, words, a, i, lo, at, out);
                runs(s, words, i + len, b, at + needle.len(), hi, out);
                return;
            }
        }
    }
}

/// Kept characters `[lo, hi)` as character spans of their pages.
fn spans(s: &Stream, lo: usize, hi: usize) -> Vec<(usize, usize, usize)> {
    let mut out: Vec<(usize, usize, usize)> = vec![];
    for &(pi, ci) in &s.from[lo..hi] {
        match out.last_mut() {
            Some(last) if last.0 == pi => last.2 = ci + 1,
            _ => out.push((pi, ci, ci + 1)),
        }
    }
    out
}

/// The lines of characters `[start, end)` of a page as quads, in reading order: a new line where
/// the text has a line end or the next box no longer shares the line's height.
#[must_use]
pub fn quads(page: &PageChars<'_>, start: usize, end: usize) -> Vec<PageQuad> {
    let mut lines: Vec<[f32; 4]> = vec![];
    let mut open = false;
    for (i, c) in page.text.chars().enumerate().take(end).skip(start) {
        let b = page.boxes.get(i).copied().flatten();
        let Some(b) = b else {
            if c == '\n' {
                open = false;
            }
            continue;
        };
        if c == '\n' {
            open = false;
            continue;
        }
        if c.is_whitespace() && b[2] - b[0] <= 0.0 {
            continue;
        }
        match lines.last_mut() {
            Some(l) if open && same_line(l, &b) => {
                l[0] = l[0].min(b[0]);
                l[1] = l[1].min(b[1]);
                l[2] = l[2].max(b[2]);
                l[3] = l[3].max(b[3]);
            }
            _ => {
                lines.push(b);
                open = true;
            }
        }
    }
    let pt = |x, y| PagePoint { x, y };
    lines
        .into_iter()
        .map(|r| PageQuad {
            page: page.page,
            p: [
                pt(r[0], r[1]),
                pt(r[2], r[1]),
                pt(r[0], r[3]),
                pt(r[2], r[3]),
            ],
        })
        .collect()
}

/// Whether box `b` continues line `l`: their heights overlap by more than half, and it is not far
/// to the left of the line's start (a new column) unless just beside it (right-to-left text runs
/// leftwards, ADR-003).
fn same_line(l: &[f32; 4], b: &[f32; 4]) -> bool {
    let overlap = l[3].min(b[3]) - l[1].max(b[1]);
    let h = (b[3] - b[1]).min(l[3] - l[1]).max(0.1);
    overlap > h * 0.5 && (b[0] >= l[0] - 2.0 || l[0] - b[2] <= h)
}

/// The text as printed of characters `[start, end)`, white space made one.
#[must_use]
pub fn printed(page: &PageChars<'_>, start: usize, end: usize) -> String {
    let s: String = page
        .text
        .chars()
        .skip(start)
        .take(end - start)
        .filter(|&c| c != '\u{ad}')
        .collect();
    crate::squash(&s)
}

#[cfg(test)]
#[allow(clippy::many_single_char_names)]
mod tests {
    use super::*;

    /// A page whose characters sit on lines of 10 points, 5 points wide each.
    fn page(text: &str) -> (String, Vec<Option<[f32; 4]>>) {
        let (mut x, mut y) = (0.0f32, 0.0f32);
        let boxes = text
            .chars()
            .map(|c| {
                if c == '\n' {
                    x = 0.0;
                    y += 10.0;
                    None
                } else {
                    let b = [x, y, x + 5.0, y + 8.0];
                    x += 5.0;
                    Some(b)
                }
            })
            .collect();
        (text.to_string(), boxes)
    }

    fn one(text: &str, quote: &str) -> Option<(Found, Vec<PageQuad>, String)> {
        let (t, b) = page(text);
        let p = [PageChars {
            page: 3,
            text: &t,
            boxes: &b,
        }];
        let f = locate(&p, quote, None)?;
        let (_, a, e) = f.spans[0];
        let q = quads(&p[0], a, e);
        let m = printed(&p[0], a, e);
        Some((f, q, m))
    }

    #[test]
    fn hyphenation_ligatures_and_quotes_do_not_matter() {
        let (f, q, m) = one(
            "We use the \u{fb01}nite ele-\nment method for “heat” trans\u{ad}fer.\nNext line.",
            "the finite element method for \"heat\" transfer",
        )
        .unwrap();
        assert!(f.exact);
        assert_eq!(q.len(), 2, "two lines");
        assert_eq!(q[0].page, 3);
        assert!(m.starts_with("the \u{fb01}nite"), "{m}");
        assert!(m.ends_with("transfer"), "{m}");
    }

    #[test]
    fn a_right_to_left_quote_is_one_quad_per_line() {
        // Text in reading order, each letter left of the one before; spaces have no box.
        let text = "شبکه عصبی مصنوعی";
        let mut x = 200.0f32;
        let boxes: Vec<Option<[f32; 4]>> = text
            .chars()
            .map(|c| {
                x -= 5.0;
                (!c.is_whitespace()).then_some([x, 0.0, x + 5.0, 8.0])
            })
            .collect();
        let p = [PageChars {
            page: 1,
            text,
            boxes: &boxes,
        }];
        let f = locate(&p, "عصبی مصنوعی", None).unwrap();
        let (_, a, e) = f.spans[0];
        assert_eq!(quads(&p[0], a, e).len(), 1);
    }

    #[test]
    fn a_quote_with_a_word_changed_is_found_but_not_exact() {
        let text = "The proposed controller reduces the settling time of the plant by forty percent compared with the baseline design.";
        let (f, _, m) = one(text, "The proposed controller reduces the settling time of the system by forty percent compared with the baseline design.").unwrap();
        assert!(!f.exact);
        assert!(f.score >= LEAST && f.score < 1.0, "{}", f.score);
        assert!(m.contains("settling time"), "{m}");
    }

    #[test]
    fn words_that_are_not_there_are_not_found() {
        assert!(
            one(
                "Heat flows from hot to cold.",
                "The moon is made of cheese entirely."
            )
            .is_none()
        );
    }

    #[test]
    fn the_place_nearest_the_page_asked_wins() {
        let (t1, b1) = page("Results are shown below.");
        let (t2, b2) = page("Results are shown below.");
        let p = [
            PageChars {
                page: 1,
                text: &t1,
                boxes: &b1,
            },
            PageChars {
                page: 7,
                text: &t2,
                boxes: &b2,
            },
        ];
        let f = locate(&p, "results are shown below", Some(6)).unwrap();
        assert_eq!(f.spans[0].0, 1);
    }

    #[test]
    fn a_quote_across_two_pages_has_a_span_on_each() {
        let (t1, b1) = page("The first part of the sentence");
        let (t2, b2) = page("continues on the next page.");
        let p = [
            PageChars {
                page: 4,
                text: &t1,
                boxes: &b1,
            },
            PageChars {
                page: 5,
                text: &t2,
                boxes: &b2,
            },
        ];
        let f = locate(&p, "part of the sentence continues on the next", None).unwrap();
        assert_eq!(f.spans.len(), 2);
        assert!(f.exact);
    }
}
