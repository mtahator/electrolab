//! Passages, locating quotes and hybrid search over real documents (KNO.2–4), without a model.
//! `EP_UPDATE_SNAPSHOT=1` rewrites `tests/passages-snapshot.json`.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use std::sync::Arc;

use common::{MANUAL, REPORT, lib, no_model};
use ep_knowledge::contract::{IndexInfo, Located, Passage, PassageKind, PassageResults};
use ep_knowledge_core::index::HashEmbedder;
use serde_json::{Value, json};

fn passages(v: Value) -> Vec<Passage> {
    serde_json::from_value(v).unwrap()
}

#[tokio::test]
async fn every_passage_is_located_and_snapshotted() {
    let Some(l) = lib(&[MANUAL, REPORT], no_model()).await else {
        return;
    };
    let mut snapshot = serde_json::Map::new();
    for (n, name) in ["manual", "report"].iter().enumerate() {
        let ps = passages(
            l.ok("knowledge.passages", json!({ "paper": l.ids[n] }))
                .await,
        );
        assert!(ps.len() >= 2, "{name}: {}", ps.len());
        for p in &ps {
            assert!(!p.quads.is_empty(), "{name}: passage {} has no place", p.n);
            assert!(
                p.quads
                    .iter()
                    .all(|q| q.page >= p.pages[0] && q.page <= p.pages[1])
            );
            assert!(p.text.chars().count() <= 1400, "{name}: {}", p.text.len());
        }
        // Each passage's own words lead back to its first page.
        for p in ps.iter().step_by(3) {
            let quote: String = p
                .text
                .split_whitespace()
                .take(14)
                .collect::<Vec<_>>()
                .join(" ");
            let at: Option<Located> = serde_json::from_value(
                l.ok(
                    "knowledge.locate",
                    json!({ "paper": l.ids[n], "quote": quote, "page": p.pages[0] }),
                )
                .await,
            )
            .unwrap();
            let at = at.unwrap_or_else(|| panic!("{name}: not located: {quote}"));
            assert!(at.exact, "{name}: {quote}");
            assert_eq!(at.page, p.pages[0], "{name}: {quote}");
        }
        snapshot.insert(
            (*name).to_string(),
            json!(
                ps.iter()
                    .map(|p| json!({
                        "section": p.section_title,
                        "kind": p.kind,
                        "pages": p.pages,
                        "start": p.text.split_whitespace().take(8).collect::<Vec<_>>().join(" "),
                        "lines": p.quads.len(),
                    }))
                    .collect::<Vec<_>>()
            ),
        );
    }
    let path =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/passages-snapshot.json");
    let got = Value::Object(snapshot);
    if std::env::var_os("EP_UPDATE_SNAPSHOT").is_some() || !path.exists() {
        std::fs::write(&path, serde_json::to_string_pretty(&got).unwrap() + "\n").unwrap();
        return;
    }
    let want: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    assert_eq!(
        got, want,
        "passages changed: look, then EP_UPDATE_SNAPSHOT=1"
    );
}

#[tokio::test]
async fn a_quote_changed_by_a_line_break_or_a_word_is_still_found() {
    let Some(l) = lib(&[MANUAL], no_model()).await else {
        return;
    };
    let ps = passages(
        l.ok("knowledge.passages", json!({ "paper": l.ids[0] }))
            .await,
    );
    let p = ps
        .iter()
        .find(|p| p.text.split_whitespace().count() > 30)
        .unwrap();
    let words: Vec<&str> = p.text.split_whitespace().take(25).collect();
    // Upper case, a word hyphenated across a line, one word changed.
    let mut changed: Vec<String> = words.iter().map(|w| w.to_uppercase()).collect();
    let long = changed.iter().position(|w| w.len() > 7).unwrap_or(3);
    let w = changed[long].clone();
    changed[long] = format!("{}-\n{}", &w[..3], &w[3..]);
    changed[20] = "zebra".into();
    let at: Located = serde_json::from_value(
        l.ok(
            "knowledge.locate",
            json!({ "paper": l.ids[0], "quote": changed.join(" ") }),
        )
        .await,
    )
    .unwrap();
    assert!(!at.exact && at.score >= 0.85, "{at:?}");
    assert_eq!(at.page, p.pages[0]);
    let none = l
        .ok("knowledge.locate", json!({ "paper": l.ids[0], "quote": "penguins migrate across frozen oceans every winter" }))
        .await;
    assert!(none.is_null());
}

#[tokio::test]
async fn words_find_passages_in_the_scope_asked() {
    let Some(l) = lib(&[MANUAL, REPORT], no_model()).await else {
        return;
    };
    for id in &l.ids {
        let i: IndexInfo =
            serde_json::from_value(l.ok("knowledge.index_paper", json!({ "paper": id })).await)
                .unwrap();
        assert!(i.passages > 0 && i.vectors == 0 && i.embedder.is_none());
    }
    // A word of the manual's second passage.
    let ps = passages(
        l.ok("knowledge.passages", json!({ "paper": l.ids[0] }))
            .await,
    );
    let word = ps[1]
        .text
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| w.len() > 7)
        .max_by_key(|w| w.len())
        .unwrap()
        .to_string();
    let r: PassageResults =
        serde_json::from_value(l.ok("knowledge.search", json!({ "query": word })).await).unwrap();
    assert!(!r.used_vectors);
    assert!(!r.hits.is_empty(), "{word}");
    assert!(
        r.hits[0]
            .passage
            .text
            .to_lowercase()
            .contains(&word.to_lowercase())
    );
    assert!(r.hits[0].score > 0.0 && r.hits[0].score <= 1.0);
    assert!(r.hits.iter().all(|h| h.terms.iter().all(|t| !t.is_empty())));
    // Only the report.
    let r: PassageResults = serde_json::from_value(
        l.ok(
            "knowledge.search",
            json!({ "query": word, "scope": { "papers": [l.ids[1]] } }),
        )
        .await,
    )
    .unwrap();
    assert!(
        r.hits
            .iter()
            .all(|h| h.passage.paper.to_string() == l.ids[1])
    );
    // Kinds.
    let r: PassageResults = serde_json::from_value(
        l.ok(
            "knowledge.search",
            json!({ "query": word, "kinds": ["definition"] }),
        )
        .await,
    )
    .unwrap();
    assert!(
        r.hits
            .iter()
            .all(|h| h.passage.kind == PassageKind::Definition)
    );
    let status = l.ok("knowledge.index_status", json!({})).await;
    assert_eq!(status.as_array().unwrap().len(), 2);
}

#[tokio::test]
async fn with_an_embedder_meaning_is_searched_too_and_the_index_is_kept() {
    let Some(l) = lib(&[MANUAL], no_model()).await else {
        return;
    };
    l.knowledge
        .use_embedder(Arc::new(HashEmbedder { dim: 128 }));
    let i: IndexInfo = serde_json::from_value(
        l.ok("knowledge.index_paper", json!({ "paper": l.ids[0] }))
            .await,
    )
    .unwrap();
    assert_eq!(i.vectors, i.passages);
    assert_eq!(i.embedder.as_deref(), Some("hash-128"));
    let ps = passages(
        l.ok("knowledge.passages", json!({ "paper": l.ids[0] }))
            .await,
    );
    let query: String = ps[2]
        .text
        .split_whitespace()
        .take(12)
        .collect::<Vec<_>>()
        .join(" ");
    let r: PassageResults =
        serde_json::from_value(l.ok("knowledge.search", json!({ "query": query })).await).unwrap();
    assert!(r.used_vectors);
    assert!(r.hits.iter().take(3).any(|h| h.passage.n == 2), "{query}");
    assert!(r.hits[0].vector_rank.is_some());
    // Opened again by new engines: nothing is made again.
    let l2 = l.again(&no_model());
    l2.knowledge
        .use_embedder(Arc::new(HashEmbedder { dim: 128 }));
    let again: IndexInfo = serde_json::from_value(
        l2.ok("knowledge.index_paper", json!({ "paper": l.ids[0] }))
            .await,
    )
    .unwrap();
    assert_eq!(again.made_ms, i.made_ms);
    let r2: PassageResults =
        serde_json::from_value(l2.ok("knowledge.search", json!({ "query": query })).await).unwrap();
    assert!(r2.used_vectors && r2.hits[0].passage.id == r.hits[0].passage.id);
}
