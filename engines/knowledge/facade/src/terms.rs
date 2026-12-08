//! Where a term is defined and used (KNO.9, CONTRACT.md *Term usage*): every form of the term
//! looked for at once with `document.search`, counted per page, definitions first.

use std::collections::BTreeMap;

use ep_bus::{CommandError, Cx};
use ep_document_contract::SearchResult;
use ep_knowledge_contract::{PageCount, TermRequest, TermUsage, Use};
use ep_knowledge_core::passage::{abbreviations, defines_term};
use ep_types::PageQuad;
use serde_json::json;

use crate::{Knowledge, failed};

/// Most places listed.
const MOST: usize = 400;

/// The forms of a term the paper uses: as written, and its abbreviation or written-out form
/// ("physics informed neural network (PINN)").
#[must_use]
pub fn forms(term: &str, texts: &[String]) -> Vec<String> {
    let term = ep_knowledge_core::squash(term);
    let mut out = vec![term.clone()];
    let low = term.to_lowercase();
    for t in texts {
        for (long, short) in abbreviations(t) {
            let other = if long.to_lowercase() == low {
                short
            } else if short.to_lowercase() == low {
                long
            } else {
                continue;
            };
            if !out.iter().any(|o| o.eq_ignore_ascii_case(&other)) {
                out.push(other);
            }
        }
    }
    out
}

/// The sentence of `before` + `matched` + `after` that holds the match.
fn sentence_of(before: &str, matched: &str, after: &str) -> String {
    let ends = |c: char| matches!(c, '.' | '?' | '!');
    let start = before
        .char_indices()
        .rfind(|(i, c)| ends(*c) && before[i + c.len_utf8()..].starts_with(' '))
        .map_or(0, |(i, c)| i + c.len_utf8());
    let end = after
        .char_indices()
        .find(|(i, c)| {
            ends(*c)
                && after[i + c.len_utf8()..]
                    .chars()
                    .next()
                    .is_none_or(char::is_whitespace)
        })
        .map_or(after.len(), |(i, c)| i + c.len_utf8());
    ep_knowledge_core::squash(&format!("{}{matched}{}", &before[start..], &after[..end]))
}

impl Knowledge {
    /// Where a term is defined and used in a paper.
    ///
    /// # Errors
    /// The paper could not be read.
    pub async fn term_usage(&self, cx: &Cx, i: TermRequest) -> Result<TermUsage, CommandError> {
        if i.term.trim().is_empty() {
            return Err(failed(
                ep_knowledge_contract::errors::NOTHING_TO_FIND,
                "no term was given",
            ));
        }
        let item = self.item(cx, i.paper).await?;
        let texts: Vec<String> = self
            .passages_of(cx, i.paper)
            .await
            .map(|ps| ps.into_iter().map(|p| p.text).collect())
            .unwrap_or_default();
        let forms = forms(&i.term, &texts);
        let terms: Vec<_> = forms.iter().map(|f| json!({ "text": f })).collect();
        let r: SearchResult = self
            .call(
                cx,
                "document.search",
                json!({
                    "papers": [item.file.hash.to_string()],
                    "terms": terms,
                    "context": { "unit": "words", "before": 25, "after": 25 },
                    "scope": { "exclude_sections": ["References", "Bibliography"] },
                    "sort": "position",
                    "limits": { "max_hits": MOST, "max_hits_per_term": MOST, "max_context_chars": MOST * 400 }
                }),
            )
            .await?;
        let mut per_page: BTreeMap<u32, u32> = BTreeMap::new();
        for c in &r.counts {
            for (page, n) in &c.per_page {
                *per_page.entry(*page).or_default() += u32::try_from(*n).unwrap_or(u32::MAX);
            }
        }
        let mut definitions = vec![];
        let mut uses = vec![];
        let mut seen: Vec<(u32, (usize, usize))> = vec![];
        for h in r.hits {
            // Two forms can find one place ("PINN" inside its written-out form's sentence).
            if seen
                .iter()
                .any(|(p, (a, b))| *p == h.page && h.char_range.0 < *b && *a < h.char_range.1)
            {
                continue;
            }
            seen.push((h.page, h.char_range));
            let sentence = sentence_of(&h.before, &h.matched, &h.after);
            let defines = forms.iter().any(|f| defines_term(&sentence, f));
            let u = Use {
                page: h.page,
                quote: ep_knowledge_core::squash(&format!("{}{}{}", h.before, h.matched, h.after)),
                matched: h.matched,
                quads: h.rects.iter().map(PageQuad::from_rect).collect(),
                defines,
            };
            if defines {
                definitions.push(u);
            } else {
                uses.push(u);
            }
        }
        let by_place = |a: &Use, b: &Use| {
            (a.page, a.quads.first().map_or(0.0, |q| q.p[0].y))
                .partial_cmp(&(b.page, b.quads.first().map_or(0.0, |q| q.p[0].y)))
                .unwrap_or(std::cmp::Ordering::Equal)
        };
        definitions.sort_by(by_place);
        uses.sort_by(by_place);
        Ok(TermUsage {
            term: i.term,
            forms,
            total: per_page.values().sum(),
            per_page: per_page
                .into_iter()
                .map(|(page, count)| PageCount { page, count })
                .collect(),
            definitions,
            uses,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_term_is_looked_for_with_its_abbreviation() {
        let texts =
            vec!["We use a physics informed neural network (PINN) to model heat.".to_string()];
        assert_eq!(
            forms("PINN", &texts),
            vec!["PINN", "physics informed neural network"]
        );
        assert_eq!(
            forms("physics informed  neural network", &texts),
            vec!["physics informed neural network", "PINN"]
        );
        assert_eq!(forms("heat", &texts), vec!["heat"]);
    }

    #[test]
    fn the_sentence_holding_a_match_is_found() {
        assert_eq!(
            sentence_of(
                "It works. The ",
                "Reynolds number",
                " is defined as ratio. Next one."
            ),
            "The Reynolds number is defined as ratio."
        );
        assert_eq!(sentence_of("", "Re", " is low"), "Re is low");
    }
}
