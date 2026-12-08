//! Hybrid search: the word list and the meaning list fused by reciprocal rank, then a short list
//! re-ranked by how much of the query a passage names (KNO.3).

use std::collections::HashMap;

use ep_knowledge_contract::{Passage, PassageKind};

/// Reciprocal-rank constant.
pub const K: f32 = 60.0;
/// How many fused results are re-ranked.
pub const SHORT_LIST: usize = 30;

/// One fused result: id, fused score, 1-based rank in the word list and in the meaning list.
#[derive(Debug, Clone, PartialEq)]
pub struct Fused {
    /// Passage id.
    pub id: String,
    /// Σ 1 / (K + rank).
    pub rrf: f32,
    /// Rank by words.
    pub text_rank: Option<u32>,
    /// Rank by meaning.
    pub vector_rank: Option<u32>,
}

/// Fuse two ranked lists, best first.
#[must_use]
pub fn rrf(text: &[(String, f32)], vectors: &[(String, f32)]) -> Vec<Fused> {
    let mut by: HashMap<&str, Fused> = HashMap::new();
    for (list, which) in [(text, 0), (vectors, 1)] {
        for (r, (id, _)) in list.iter().enumerate() {
            let rank = u32::try_from(r + 1).unwrap_or(u32::MAX);
            let f = by.entry(id.as_str()).or_insert_with(|| Fused {
                id: id.clone(),
                rrf: 0.0,
                text_rank: None,
                vector_rank: None,
            });
            #[allow(clippy::cast_precision_loss)]
            {
                f.rrf += 1.0 / (K + rank as f32);
            }
            if which == 0 {
                f.text_rank = Some(rank);
            } else {
                f.vector_rank = Some(rank);
            }
        }
    }
    let mut out: Vec<Fused> = by.into_values().collect();
    out.sort_by(|a, b| b.rrf.total_cmp(&a.rrf).then_with(|| a.id.cmp(&b.id)));
    out
}

/// Words of the query that carry meaning (stems), each once, in order.
#[must_use]
pub fn query_words(query: &str) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for w in crate::content(query) {
        if !out.contains(&w) {
            out.push(w);
        }
    }
    out
}

/// Score of a passage for the query in `[0, 1]`, and the query words it holds.
#[must_use]
pub fn rerank_score(
    fused_share: f32,
    words: &[String],
    passage: &Passage,
    kinds: &[PassageKind],
) -> (f32, Vec<String>) {
    let have: std::collections::HashSet<String> =
        crate::content(&format!("{} {}", passage.section_title, passage.text)).collect();
    let met: Vec<String> = words
        .iter()
        .filter(|w| have.contains(*w))
        .cloned()
        .collect();
    #[allow(clippy::cast_precision_loss)]
    let cover = if words.is_empty() {
        0.0
    } else {
        met.len() as f32 / words.len() as f32
    };
    let kind = if kinds.is_empty() || kinds.contains(&passage.kind) {
        1.0
    } else {
        0.0
    };
    let s = 0.45 * fused_share + 0.45 * cover + 0.10 * kind;
    (s.clamp(0.0, 1.0), met)
}

/// Notation folded for the word index: `C_p`, `C_{p}` and `C^{p}` become `Cp`; `\alpha` becomes
/// `alpha`.
#[must_use]
pub fn fold(text: &str) -> String {
    text.chars()
        .filter(|c| !matches!(c, '_' | '{' | '}' | '^' | '\\' | '$'))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn l(ids: &[&str]) -> Vec<(String, f32)> {
        ids.iter().map(|i| ((*i).to_string(), 1.0)).collect()
    }

    #[test]
    fn what_both_lists_find_comes_first() {
        let f = rrf(&l(&["a", "b", "c"]), &l(&["c", "d"]));
        assert_eq!(f[0].id, "c");
        assert_eq!(f[0].text_rank, Some(3));
        assert_eq!(f[0].vector_rank, Some(1));
        assert_eq!(f.len(), 4);
    }

    #[test]
    fn symbols_are_folded() {
        assert_eq!(fold("C_{p} and C_p and $\\alpha$"), "Cp and Cp and alpha");
    }
}
