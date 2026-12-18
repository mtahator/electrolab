//! Right-to-left lines in reading order (ADR-003: the Document core re-orders right-to-left
//! text; spike S2, finding 3).
//!
//! A PDF draws text; it does not write it down. `PDFium` gives a line's characters in the order of
//! the content stream after its own guess at their direction, and for Persian that guess is often
//! wrong: in a page printed from a browser most words arrive with their letters in drawing order,
//! left to right, English inside the line arrives word by word from the right, both brackets of a
//! pair arrive as `)`, and a space can land on the wrong side of a bracket. So a line that holds
//! right-to-left letters is read again from where its characters stand: letters sorted left to
//! right, spaces put in the widest gaps (as many as `PDFium` gave), and the line read the way the
//! Unicode bidirectional algorithm (UAX #9) lays a line out, backwards.
//!
//! A drawn line cannot always be read back exactly ("Python ۳" beside a Persian word may have been
//! written either way round), so where UAX #9 needs the order being recovered, three guesses stand
//! in: a line with letters of both directions is read from the right when most of its letters, or
//! most of the page's, are right to left; a European digit after English words belongs to them, a
//! Persian or Arabic-Indic digit to the Persian text; and a bracket's role comes from the side it
//! hugs. Lines without right-to-left letters stay exactly as given.

use unicode_bidi::{BidiClass, bidi_class};

use crate::pdf::union;

/// A character and its box in page space (y down), as [`crate::pdf::page_text`] holds them.
pub type Item = (char, Option<[f32; 4]>);

/// What a character is for reading a line.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Kind {
    /// A right-to-left letter (bidi class R or AL).
    Rtl,
    /// A left-to-right letter (L).
    Ltr,
    /// A digit (EN or AN); `arabic` for Arabic-Indic and Persian digits.
    Digit { arabic: bool },
    /// A separator that joins digits: `,` `.` `/` `:` (CS).
    Cs,
    /// A separator that joins European digits only: `+` `-` (ES).
    Es,
    /// A sign beside European digits: `%` `$` `°` (ET).
    Term,
    /// A bracket or quotation mark of a pair.
    Bracket,
    /// A mark or joiner: vowel signs, hamza above, zero-width joiners, soft hyphen (NSM, BN).
    Mark,
    /// A space between words.
    Space,
    /// Anything else: punctuation and symbols.
    Other,
}

/// Brackets as (opening, closing).
const PAIRS: [(char, char); 5] = [('(', ')'), ('[', ']'), ('{', '}'), ('<', '>'), ('«', '»')];

fn kind(c: char) -> Kind {
    if c.is_whitespace() {
        return Kind::Space;
    }
    if PAIRS.iter().any(|&(o, e)| c == o || c == e) {
        return Kind::Bracket;
    }
    match bidi_class(c) {
        BidiClass::R | BidiClass::AL => Kind::Rtl,
        BidiClass::L => Kind::Ltr,
        BidiClass::EN => Kind::Digit {
            arabic: matches!(c, '\u{6F0}'..='\u{6F9}'),
        },
        BidiClass::AN => Kind::Digit { arabic: true },
        BidiClass::CS => Kind::Cs,
        BidiClass::ES => Kind::Es,
        BidiClass::ET => Kind::Term,
        BidiClass::NSM | BidiClass::BN => Kind::Mark,
        _ => Kind::Other,
    }
}

fn count(items: &[Item], want: Kind) -> usize {
    items.iter().filter(|&&(c, _)| kind(c) == want).count()
}

/// The characters of a page with every line that holds right-to-left letters in reading order. A
/// line ends at '\n' or where the next character is not beside it (as `page_text` splits lines),
/// unless the next piece stands beside it on the same drawn line; line ends stay where they are,
/// and every character keeps its box.
#[must_use]
pub fn reading_order(items: Vec<Item>) -> Vec<Item> {
    let rtl = count(&items, Kind::Rtl);
    if rtl == 0 {
        return items;
    }
    let page_rtl = rtl >= count(&items, Kind::Ltr);
    let mut out = Vec::with_capacity(items.len());
    let mut line = Line::default();
    for piece in pieces(items) {
        if !line.takes(&piece) {
            line.read(page_rtl, &mut out);
        }
        line.pieces.push(piece);
    }
    line.read(page_rtl, &mut out);
    out
}

/// Characters up to a line end as `PDFium` gave them: '\n', or a jump in height.
#[derive(Default)]
struct Piece {
    items: Vec<Item>,
    /// The '\n' that ended it, if one did.
    end: Option<Item>,
    /// The box around its letters.
    rect: Option<[f32; 4]>,
}

fn pieces(items: Vec<Item>) -> Vec<Piece> {
    let mut found = Vec::new();
    let mut piece = Piece::default();
    for item in items {
        let (c, b) = item;
        if c == '\n' {
            piece.end = Some(item);
            found.push(std::mem::take(&mut piece));
            continue;
        }
        if matches!((piece.rect, b), (Some(l), Some(r)) if r[1] > l[3] || r[3] < l[1]) {
            found.push(std::mem::take(&mut piece));
        }
        if let Some(r) = b
            && !c.is_whitespace()
        {
            piece.rect = Some(union(piece.rect, r));
        }
        piece.items.push(item);
    }
    found.push(piece);
    found
}

/// Pieces that stand side by side on one drawn line. `PDFium` ends a line where the baseline
/// moves, as around a raised citation "[۱]", and gives the pieces of a right-to-left line from
/// the left; read as one line, they come back in order.
#[derive(Default)]
struct Line {
    pieces: Vec<Piece>,
}

impl Line {
    /// Whether `next` stands beside the pieces so far: its middle within their height (or theirs
    /// within its), and clear of each of them sideways.
    fn takes(&self, next: &Piece) -> bool {
        let Some(n) = next.rect else {
            return false;
        };
        let mut rects = Vec::with_capacity(self.pieces.len());
        for p in &self.pieces {
            match p.rect {
                Some(r) => rects.push(r),
                None => return false,
            }
        }
        let Some(all) = rects.iter().copied().reduce(|a, b| union(Some(a), b)) else {
            return false;
        };
        let within = |r: [f32; 4], y: f32| r[1] <= y && y <= r[3];
        let level =
            within(all, f32::midpoint(n[1], n[3])) || within(n, f32::midpoint(all[1], all[3]));
        let clear = rects
            .iter()
            .all(|r| n[0] >= r[2] - 1.0 || n[2] <= r[0] + 1.0);
        level && clear
    }

    /// Writes the line in reading order and starts a new one. The line ends between its pieces
    /// go; the last one stays. A line without right-to-left letters stays as given.
    fn read(&mut self, page_rtl: bool, out: &mut Vec<Item>) {
        let pieces = std::mem::take(&mut self.pieces);
        if pieces.iter().all(|p| count(&p.items, Kind::Rtl) == 0) {
            for p in pieces {
                out.extend(p.items);
                out.extend(p.end);
            }
            return;
        }
        let mut items = Vec::new();
        let mut piece_of = Vec::new();
        let mut end = None;
        for (k, p) in pieces.into_iter().enumerate() {
            piece_of.extend(std::iter::repeat_n(k, p.items.len()));
            items.extend(p.items);
            end = p.end;
        }
        out.extend(line_order(items, &piece_of, page_rtl));
        out.extend(end);
    }
}

/// One line in reading order; unchanged when it holds no right-to-left letter. `piece_of` says
/// which piece of the line each character came in.
fn line_order(line: Vec<Item>, piece_of: &[usize], page_rtl: bool) -> Vec<Item> {
    let (rtl, ltr) = (count(&line, Kind::Rtl), count(&line, Kind::Ltr));
    if rtl == 0 {
        return line;
    }
    let Some(drawn) = Drawn::of(&line, piece_of) else {
        return line;
    };
    let seq = drawn.tokens();
    let kinds: Vec<Kind> = seq
        .iter()
        .map(|t| match *t {
            Tok::Letter(i) => kind(line[i].0),
            Tok::Space => Kind::Space,
        })
        .collect();
    // Numbers after Arabic letters follow Arabic rules (UAX #9 W2); after Hebrew, European ones.
    let arabic = line.iter().any(|&(c, _)| bidi_class(c) == BidiClass::AL);
    let order = if rtl >= ltr || page_rtl {
        from_the_right(&kinds, arabic)
    } else {
        from_the_left(&kinds, arabic)
    };
    let mut out = Vec::with_capacity(line.len());
    for (p, backwards) in order {
        match seq[p] {
            Tok::Space => out.push((' ', None)),
            Tok::Letter(i) => {
                out.push((bracket(line[i].0, &kinds, p, backwards), line[i].1));
                out.extend(drawn.riders[i].iter().map(|&m| line[m]));
            }
        }
    }
    out
}

/// A line as drawn, left to right: a letter, or a space between words.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Tok {
    /// Index of the character in the line.
    Letter(usize),
    Space,
}

/// A line's letters as drawn and what rides on them.
struct Drawn {
    /// Letters left to right, each with whether a space follows it.
    letters: Vec<(usize, bool)>,
    /// What follows each letter, by index in the line: its marks (a mark with a box rides on the
    /// letter under it) and the characters without a box that came after it.
    riders: Vec<Vec<usize>>,
}

impl Drawn {
    fn of(line: &[Item], piece_of: &[usize]) -> Option<Self> {
        let placed = |&(c, b): &Item| b.is_some() && !matches!(kind(c), Kind::Space | Kind::Mark);
        let mut letters: Vec<usize> = (0..line.len()).filter(|&i| placed(&line[i])).collect();
        if letters.is_empty() {
            return None;
        }
        let bx = |i: usize| line[i].1.unwrap_or_default();
        let centre = |i: usize| f32::midpoint(bx(i)[0], bx(i)[2]);

        let mut riders = vec![Vec::new(); line.len()];
        let (mut before, mut gap, mut spaces) = (None, false, 0);
        for (i, item) in line.iter().enumerate() {
            if kind(item.0) == Kind::Space {
                gap = true;
                continue;
            }
            if placed(item) {
                // Spaces count only between letters of one piece, not at the ends of a piece.
                if before.is_some_and(|b: usize| piece_of[b] == piece_of[i]) && gap {
                    spaces += 1;
                }
                (before, gap) = (Some(i), false);
                continue;
            }
            let host = match item.1 {
                Some(r) => {
                    let x = f32::midpoint(r[0], r[2]);
                    let off = |k: usize| (bx(k)[0] - x).max(x - bx(k)[2]).max(0.0);
                    let from_centre = |k: usize| (centre(k) - x).abs();
                    letters.iter().copied().min_by(|&a, &b| {
                        off(a)
                            .total_cmp(&off(b))
                            .then(from_centre(a).total_cmp(&from_centre(b)))
                    })
                }
                None => before.or_else(|| letters.first().copied()),
            };
            if let Some(h) = host {
                riders[h].push(i);
            }
        }

        // The spaces go to the widest gaps; gaps narrower than 0.15 of the usual letter height
        // are inside words (kerning). Where two pieces meet, the gap alone decides.
        let mut heights: Vec<f32> = letters.iter().map(|&i| bx(i)[3] - bx(i)[1]).collect();
        heights.sort_by(f32::total_cmp);
        let floor = 0.15 * heights[heights.len() / 2];
        letters.sort_by(|&a, &b| centre(a).total_cmp(&centre(b)));
        let gaps: Vec<f32> = letters
            .windows(2)
            .map(|w| bx(w[1])[0] - bx(w[0])[2])
            .collect();
        let meet = |g: usize| piece_of[letters[g]] != piece_of[letters[g + 1]];
        let mut widest: Vec<usize> = (0..gaps.len())
            .filter(|&g| gaps[g] > floor && !meet(g))
            .collect();
        widest.sort_by(|&a, &b| gaps[b].total_cmp(&gaps[a]));
        let mut space_after = vec![false; letters.len()];
        for &g in widest.iter().take(spaces) {
            space_after[g] = true;
        }
        for g in (0..gaps.len()).filter(|&g| meet(g) && gaps[g] > floor) {
            space_after[g] = true;
        }
        Some(Self {
            letters: letters.into_iter().zip(space_after).collect(),
            riders,
        })
    }

    fn tokens(&self) -> Vec<Tok> {
        let mut seq = Vec::with_capacity(self.letters.len() * 2);
        for &(i, space) in &self.letters {
            seq.push(Tok::Letter(i));
            if space {
                seq.push(Tok::Space);
            }
        }
        seq
    }
}

/// Whether the token at `p` touches a letter or digit on its left, and on its right.
fn hugs(kinds: &[Kind], p: usize) -> (bool, bool) {
    let content = |q: Option<usize>| {
        q.and_then(|q| kinds.get(q))
            .is_some_and(|k| matches!(k, Kind::Rtl | Kind::Ltr | Kind::Digit { .. }))
    };
    (content(p.checked_sub(1)), content(p.checked_add(1)))
}

/// A bracket's role from the side it hugs: hugging what is on its right it opens a run read from
/// the left and closes one read from the right (`backwards`), whatever glyph the PDF named.
fn bracket(c: char, kinds: &[Kind], p: usize, backwards: bool) -> char {
    let Some(&(open, close)) = PAIRS.iter().find(|&&(o, e)| c == o || c == e) else {
        return c;
    };
    match hugs(kinds, p) {
        (false, true) if backwards => close,
        (false, true) => open,
        (true, false) if backwards => open,
        (true, false) => close,
        _ => c,
    }
}

/// The runs of `kinds` that start and end with a `strong` kind and hold no `stop` kind (inclusive
/// ends).
fn runs(
    kinds: &[Kind],
    strong: impl Fn(Kind) -> bool,
    stop: impl Fn(Kind) -> bool,
) -> Vec<(usize, usize)> {
    let mut found = Vec::new();
    let mut p = 0;
    while p < kinds.len() {
        if !strong(kinds[p]) {
            p += 1;
            continue;
        }
        let mut last = p;
        let mut q = p + 1;
        while q < kinds.len() && !stop(kinds[q]) {
            if strong(kinds[q]) {
                last = q;
            }
            q += 1;
        }
        found.push((p, last));
        p = last + 1;
    }
    found
}

/// The numbers in `start..end` (inclusive ends), read from the left wherever they stand: digits
/// with one separator between two of them (UAX #9 W4) and, for European numbers, the signs beside
/// them (W5).
fn numbers(kinds: &[Kind], start: usize, end: usize, european: bool) -> Vec<(usize, usize)> {
    let digit = |p: usize| matches!(kinds[p], Kind::Digit { .. });
    let joins = |p: usize| kinds[p] == Kind::Cs || (european && kinds[p] == Kind::Es);
    let mut found = Vec::new();
    let (mut p, mut low) = (start, start);
    while p < end {
        if !digit(p) {
            p += 1;
            continue;
        }
        let (mut a, mut z) = (p, p);
        loop {
            if z + 1 < end && digit(z + 1) {
                z += 1;
            } else if z + 2 < end && joins(z + 1) && digit(z + 2) {
                z += 2;
            } else {
                break;
            }
        }
        if european {
            while a > low && kinds[a - 1] == Kind::Term {
                a -= 1;
            }
            while z + 1 < end && kinds[z + 1] == Kind::Term {
                z += 1;
            }
        }
        found.push((a, z));
        (p, low) = (z + 1, z + 1);
    }
    found
}

/// Positions `start..end` read from the right, except that each of `blocks` (sorted, apart,
/// inside) is read from the left; each comes with whether it was read from the right.
fn backwards(start: usize, end: usize, blocks: &[(usize, usize)], out: &mut Vec<(usize, bool)>) {
    let mut rest = blocks;
    let mut k = end;
    while k > start {
        k -= 1;
        if let Some((&(a, z), before)) = rest.split_last()
            && z == k
        {
            out.extend((a..=z).map(|p| (p, false)));
            rest = before;
            k = a;
        } else {
            out.push((k, true));
        }
    }
}

/// A line read from the right. Runs of left-to-right words are read from the left, with the
/// European numbers after them (UAX #9 W7) and the brackets they open and close (N0); so are
/// numbers, and runs side by side are one ("3D").
fn from_the_right(kinds: &[Kind], arabic: bool) -> Vec<(usize, bool)> {
    let n = kinds.len();
    let european = numbers(kinds, 0, n, true);
    let bracket_hugging =
        |q: usize, side: (bool, bool)| kinds[q] == Kind::Bracket && hugs(kinds, q) == side;
    let mut blocks: Vec<(usize, usize)> = Vec::new();
    for (mut s, mut e) in runs(kinds, |t| t == Kind::Ltr, |t| t == Kind::Rtl) {
        // "Windows 10", "GPT-4".
        let next = (e + 1..n).find(|&q| kinds[q] == Kind::Rtl).unwrap_or(n);
        if let Some(f) = (e + 1..next)
            .rev()
            .find(|&q| kinds[q] == (Kind::Digit { arabic: false }))
            && let Some(&(_, z)) = european.iter().find(|&&(a, z)| a <= f && f <= z)
        {
            e = z;
        }
        // "BERT (Bidirectional …)": a bracket opened inside the run is closed at its edge.
        let opened = (s..=e)
            .filter(|&q| bracket_hugging(q, (false, true)))
            .count();
        let closed = (s..=e)
            .filter(|&q| bracket_hugging(q, (true, false)))
            .count();
        if opened > closed && e + 1 < n && bracket_hugging(e + 1, (true, false)) {
            e += 1;
        }
        if closed > opened && s > 0 && bracket_hugging(s - 1, (false, true)) {
            s -= 1;
        }
        blocks.push((s, e));
    }
    let mut all = blocks.clone();
    for (a, z) in numbers(kinds, 0, n, !arabic) {
        if !blocks.iter().any(|&(s, e)| s <= a && a <= e) {
            all.push((a, z));
        }
    }
    all.sort_unstable();
    let mut merged: Vec<(usize, usize)> = Vec::with_capacity(all.len());
    for (a, z) in all {
        match merged.last_mut() {
            Some(last) if last.1 + 1 >= a => last.1 = last.1.max(z),
            _ => merged.push((a, z)),
        }
    }
    let mut out = Vec::with_capacity(n);
    backwards(0, n, &merged, &mut out);
    out
}

/// A line read from the left. Runs of right-to-left words, with the Persian or Arabic-Indic
/// numbers beside them, are read from the right, and their numbers from the left again.
fn from_the_left(kinds: &[Kind], arabic: bool) -> Vec<(usize, bool)> {
    let n = kinds.len();
    let mut out = Vec::with_capacity(n);
    let mut k = 0;
    for (s, e) in runs(
        kinds,
        |t| matches!(t, Kind::Rtl | Kind::Digit { arabic: true }),
        |t| t == Kind::Ltr,
    ) {
        out.extend((k..s).map(|p| (p, false)));
        backwards(s, e + 1, &numbers(kinds, s, e + 1, !arabic), &mut out);
        k = e + 1;
    }
    out.extend((k..n).map(|p| (p, false)));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(items: &[Item]) -> String {
        items.iter().map(|&(c, _)| c).collect()
    }

    fn read(items: Vec<Item>) -> String {
        text(&reading_order(items))
    }

    /// A line as a browser draws it, given left to right: letters 6 wide side by side, 3 between
    /// words, `PDFium`'s spaces without a box.
    fn drawn(visual: &str) -> Vec<Item> {
        drawn_at(visual, 100.0, 100.0)
    }

    fn drawn_at(visual: &str, mut x: f32, y: f32) -> Vec<Item> {
        let mut out = Vec::new();
        for c in visual.chars() {
            if c == ' ' {
                out.push((' ', None));
                x += 3.0;
            } else {
                out.push((c, Some([x, y, x + 6.0, y + 12.0])));
                x += 6.0;
            }
        }
        out
    }

    /// Where a drawn piece ends on the right.
    fn right(items: &[Item]) -> f32 {
        items
            .iter()
            .filter_map(|&(_, b)| b)
            .map(|r| r[2])
            .fold(0.0, f32::max)
    }

    /// The same line drawn 30 lower.
    fn lower(items: Vec<Item>) -> Vec<Item> {
        items
            .into_iter()
            .map(|(c, b)| (c, b.map(|r| [r[0], r[1] + 30.0, r[2], r[3] + 30.0])))
            .collect()
    }

    /// A right-to-left word as drawn: its letters from the right.
    fn rev(word: &str) -> String {
        word.chars().rev().collect()
    }

    /// Line 2 of page 1 of the Persian fixture (`fawiki-artificial-neural-network.pdf`) as
    /// `PDFium` gives it, boxes in page space: most words with their letters left to right, the
    /// English words from the right, both brackets as ')', a space on the wrong side of the first.
    const FIXTURE_LINE: [Item; 85] = [
        ('ش', Some([541.1, 123.7, 551.9, 132.8])),
        ('ب', Some([536.5, 128.5, 542.0, 135.6])),
        ('ک', Some([530.4, 124.0, 537.4, 132.8])),
        ('ه', Some([524.0, 125.6, 531.3, 132.8])),
        ('ه', Some([516.0, 126.0, 523.2, 132.8])),
        ('ا', Some([512.9, 123.8, 517.0, 132.8])),
        ('ی', Some([502.3, 116.5, 512.2, 140.1])),
        (' ', None),
        ('ی', Some([466.3, 129.8, 476.5, 135.5])),
        ('ب', Some([475.6, 128.5, 481.1, 135.6])),
        ('ص', Some([480.2, 127.5, 493.2, 133.0])),
        ('ع', Some([492.2, 126.7, 498.5, 132.8])),
        (' ', None),
        ('ی', Some([416.6, 129.8, 426.9, 135.5])),
        ('ع', Some([425.9, 126.7, 432.1, 132.8])),
        ('و', Some([432.9, 127.8, 439.8, 135.5])),
        ('ن', Some([438.9, 125.5, 444.4, 132.8])),
        ('ص', Some([443.5, 127.5, 456.5, 133.0])),
        ('م', Some([455.5, 127.7, 461.9, 132.8])),
        (')', Some([409.1, 123.5, 411.8, 134.3])),
        (' ', None),
        ('A', Some([382.0, 121.6, 390.2, 135.6])),
        ('N', Some([390.2, 121.6, 399.2, 135.6])),
        ('N', Some([399.2, 121.6, 408.2, 135.6])),
        (' ', None),
        ('-', Some([374.7, 116.4, 378.5, 139.3])),
        (' ', None),
        ('N', Some([314.9, 121.6, 323.9, 135.6])),
        ('e', Some([323.9, 121.6, 331.2, 135.6])),
        ('t', Some([331.2, 121.6, 335.9, 135.6])),
        ('w', Some([335.9, 121.6, 345.7, 135.6])),
        ('o', Some([345.7, 121.6, 353.1, 135.6])),
        ('r', Some([353.1, 121.6, 358.0, 135.6])),
        ('k', Some([358.0, 121.6, 365.0, 135.6])),
        ('s', Some([365.0, 121.6, 371.2, 135.6])),
        (' ', None),
        ('N', Some([271.8, 121.6, 280.8, 135.6])),
        ('e', Some([280.8, 121.6, 288.2, 135.6])),
        ('u', Some([288.2, 121.6, 295.8, 135.6])),
        ('r', Some([295.8, 121.6, 300.7, 135.6])),
        ('a', Some([300.7, 121.6, 308.1, 135.6])),
        ('l', Some([308.1, 121.6, 311.4, 135.6])),
        (' ', None),
        ('A', Some([219.0, 121.6, 227.2, 135.6])),
        ('r', Some([227.2, 121.6, 232.2, 135.6])),
        ('t', Some([232.2, 121.6, 236.9, 135.6])),
        ('i', Some([236.9, 121.6, 240.2, 135.6])),
        ('f', Some([240.5, 123.5, 243.6, 132.8])),
        ('i', Some([243.6, 123.5, 246.6, 132.8])),
        ('c', Some([247.8, 121.6, 254.3, 135.6])),
        ('i', Some([254.3, 121.6, 257.7, 135.6])),
        ('a', Some([257.7, 121.6, 265.0, 135.6])),
        ('l', Some([265.0, 121.6, 268.3, 135.6])),
        (' ', None),
        (')', Some([215.4, 123.5, 218.1, 134.3])),
        ('ا', Some([204.7, 124.0, 207.9, 132.8])),
        ('ی', Some([207.3, 127.8, 210.2, 135.1])),
        (' ', None),
        ('ه', Some([191.7, 126.5, 197.7, 132.8])),
        ('ب', Some([197.1, 127.8, 199.8, 135.0])),
        (' ', None),
        ('ز', Some([183.2, 116.4, 187.9, 139.3])),
        ('ب', Some([180.2, 127.8, 182.8, 135.0])),
        ('ا', Some([177.6, 124.0, 180.8, 132.8])),
        ('ن', Some([168.5, 116.4, 176.7, 139.3])),
        (' ', None),
        ('ر', Some([132.9, 128.6, 138.6, 135.5])),
        ('ت', Some([138.0, 125.4, 141.2, 132.8])),
        ('ه', Some([141.6, 116.4, 146.4, 139.3])),
        ('د', Some([146.4, 116.4, 152.2, 139.3])),
        ('ا', Some([153.0, 124.0, 156.3, 132.8])),
        ('س', Some([155.7, 127.8, 164.5, 132.8])),
        (' ', None),
        ('ش', Some([118.4, 123.7, 129.2, 132.8])),
        ('ب', Some([113.8, 128.5, 119.3, 135.6])),
        ('ک', Some([107.7, 124.0, 114.7, 132.8])),
        ('ه', Some([101.3, 125.6, 108.6, 132.8])),
        ('ه', Some([93.3, 126.0, 100.5, 132.8])),
        ('ا', Some([90.2, 123.8, 94.3, 132.8])),
        ('ی', Some([79.6, 116.5, 89.5, 140.1])),
        (' ', None),
        ('ی', Some([43.6, 129.8, 53.8, 135.5])),
        ('ب', Some([52.9, 128.5, 58.4, 135.6])),
        ('ص', Some([57.5, 127.5, 70.5, 133.0])),
        ('ع', Some([69.5, 126.7, 75.7, 132.8])),
    ];

    #[test]
    fn right_to_left_text_is_read_in_logical_order() {
        let read = reading_order(FIXTURE_LINE.to_vec());
        // The zero-width non-joiners of شبکه‌های and ساده‌تر are not in the PDF's text.
        assert_eq!(
            text(&read),
            "شبکههای عصبی مصنوعی (Artificial Neural Networks - ANN) یا به زبان سادهتر شبکههای عصبی"
        );
        let boxes = |v: &[Item]| {
            let mut b: Vec<[u32; 4]> = v
                .iter()
                .filter_map(|&(_, b)| b)
                .map(|r| r.map(f32::to_bits))
                .collect();
            b.sort_unstable();
            b
        };
        assert_eq!(
            boxes(&read),
            boxes(&FIXTURE_LINE),
            "every letter keeps its box"
        );
    }

    #[test]
    fn letters_read_the_same_in_whatever_order_they_come() {
        let mut given = drawn(&rev("شبکه"));
        assert_eq!(read(given.clone()), "شبکه");
        given.reverse();
        assert_eq!(read(given), "شبکه");
    }

    #[test]
    fn numbers_and_english_in_a_persian_line_keep_their_order() {
        for (visual, logical) in [
            (format!("۱۲ {}", rev("صفحه")), "صفحه ۱۲"),
            (format!("(۱۲) {}", rev("معادله")), "معادله (۱۲)"),
            (format!("۱۳۹۸/۰۵/۱۲ {}", rev("سال")), "سال ۱۳۹۸/۰۵/۱۲"),
            (format!("٪۲۰ {}", rev("رشد")), "رشد ۲۰٪"),
            (format!("۲۰-۱۰ {}", rev("بازه")), "بازه ۱۰-۲۰"),
            (format!("4 × 3 {}", rev("ابعاد")), "ابعاد 3 × 4"),
            (
                format!("{} Windows 10 {}", rev("است"), rev("نسخه")),
                "نسخه Windows 10 است",
            ),
            (
                format!("{} GPT-4 {}", rev("را"), rev("مدل")),
                "مدل GPT-4 را",
            ),
            (format!("{} 3D {}", rev("است"), rev("مدل")), "مدل 3D است"),
        ] {
            assert_eq!(read(drawn(&visual)), logical, "drawn as {visual}");
        }
    }

    #[test]
    fn a_persian_page_reads_its_mixed_lines_from_the_right() {
        // A line of Persian alone is drawn wholly from the right.
        let mut page = drawn(&rev("شبکه عصبی مصنوعی یک مدل محاسباتی است"));
        page.push(('\n', None));
        let mixed = format!("{} BERT (Bidirectional Encoder) {}", rev("را"), rev("مدل"));
        page.extend(lower(drawn(&mixed)));
        assert_eq!(
            read(page),
            "شبکه عصبی مصنوعی یک مدل محاسباتی است\nمدل BERT (Bidirectional Encoder) را"
        );
    }

    #[test]
    fn a_persian_word_in_an_english_line_is_read_in_place() {
        let line = format!("see {} here", rev("شبکه"));
        assert_eq!(read(drawn(&line)), "see شبکه here");
        let line = format!("see (۱۲ {}) here", rev("صفحه"));
        assert_eq!(read(drawn(&line)), "see (صفحه ۱۲) here");
    }

    #[test]
    fn a_raised_citation_keeps_its_place_in_the_line() {
        // PDFium ends the line around the raised "[۱]" and gives the pieces from the left, the
        // brackets named as they look: "روبرو هستیم\n]۱[\nمحدب نیست." as text.
        let left = drawn(&rev("روبرو هستیم"));
        let cite = drawn_at("]۱[", right(&left) + 3.0, 96.0);
        let rest = drawn_at(&rev("محدب نیست."), right(&cite), 100.0);
        let mut page = left;
        page.push(('\n', None));
        page.extend(cite);
        page.push(('\n', None));
        page.extend(rest);
        page.push(('\n', None));
        assert_eq!(read(page), "محدب نیست.[۱] روبرو هستیم\n");
    }

    #[test]
    fn a_mark_follows_its_letter() {
        // شیوهٔ: the hamza above ه comes first here, and stands over the leftmost letter.
        let mut given = vec![('\u{654}', Some([101.0, 100.0, 104.0, 106.0]))];
        given.extend(drawn(&rev("شیوه")));
        assert_eq!(read(given), "شیوه\u{654}");
    }

    #[test]
    fn spaces_at_the_ends_of_a_line_stay_out_of_its_words() {
        // A gap inside the word wider than kerning, and spaces before and after the letters.
        let mut given = vec![(' ', None)];
        given.extend(
            drawn(&rev("زمینه"))
                .into_iter()
                .enumerate()
                .map(|(i, (c, b))| {
                    let push = if i >= 3 { 2.0 } else { 0.0 };
                    (c, b.map(|r| [r[0] + push, r[1], r[2] + push, r[3]]))
                }),
        );
        given.push((' ', None));
        assert_eq!(read(given), "زمینه");
    }

    #[test]
    fn each_line_is_read_alone_and_line_ends_stay() {
        let first = drawn(&rev("زمینه"));
        let second = lower(drawn(&rev("شبکه")));
        let mut page = first.clone();
        page.push(('\n', None));
        page.extend(second.clone());
        assert_eq!(read(page), "زمینه\nشبکه");
        // Without a line end the lines are told apart by height.
        let mut page = first;
        page.extend(second);
        assert_eq!(read(page), "زمینهشبکه");
    }

    #[test]
    fn lines_without_right_to_left_letters_are_untouched() {
        // Out of order on purpose: nothing is sorted when no letter is right to left, not even on
        // a page that has some.
        let given = vec![
            ('b', Some([110.0, 100.0, 115.0, 112.0])),
            ('a', Some([100.0, 100.0, 105.0, 112.0])),
            (' ', None),
            ('(', Some([90.0, 100.0, 93.0, 112.0])),
        ];
        assert_eq!(reading_order(given.clone()), given);
        let mut page = drawn(&rev("زمینه"));
        page.push(('\n', None));
        page.extend(lower(given.clone()));
        assert_eq!(reading_order(page)[6..], lower(given)[..]);
    }
}
