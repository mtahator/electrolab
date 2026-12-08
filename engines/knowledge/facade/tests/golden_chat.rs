//! The golden chat set (P0.C.3, `fixtures/golden/chat/questions.toml`).
//! Always: every golden passage is located on its page, and the answering page is among the first
//! ten passages found for the question (recall@10, words only). With the real model
//! (`EP_LLM_DIR`, `--ignored`): answers cite the answering page; unanswerable questions say so.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    clippy::cast_precision_loss,
    clippy::missing_panics_doc
)]

mod common;

use std::collections::BTreeMap;

use common::{lib, no_model, root};
use ep_knowledge::contract::{Located, PassageResults};
use serde::Deserialize;
use serde_json::json;

#[derive(Deserialize)]
pub struct Least {
    pub located: f32,
    pub recall10: f32,
    pub cites_page: f32,
    pub cannot_answer: f32,
}

#[derive(Deserialize, Clone)]
pub struct Case {
    pub paper: String,
    pub q: String,
    #[serde(default)]
    pub page: u32,
    #[serde(default)]
    pub passage: String,
    #[serde(default)]
    pub expect: Vec<String>,
    #[serde(default = "yes")]
    pub answerable: bool,
}

fn yes() -> bool {
    true
}

#[derive(Deserialize)]
pub struct Golden {
    pub least: Least,
    pub case: Vec<Case>,
}

#[must_use]
pub fn golden() -> Golden {
    let t = std::fs::read_to_string(root().join("fixtures/golden/chat/questions.toml")).unwrap();
    toml::from_str(&t).unwrap()
}

#[test]
fn the_set_is_big_enough_and_well_formed() {
    let g = golden();
    assert!(g.case.len() >= 50, "{}", g.case.len());
    let unanswerable = g.case.iter().filter(|c| !c.answerable).count();
    assert!(unanswerable >= 5);
    for c in g.case.iter().filter(|c| c.answerable) {
        assert!(
            c.page > 0 && !c.passage.is_empty() && !c.expect.is_empty(),
            "{}",
            c.q
        );
    }
}

#[tokio::test]
async fn golden_passages_are_located_and_found() {
    let g = golden();
    let files: Vec<String> = {
        let mut f: Vec<String> = g.case.iter().map(|c| c.paper.clone()).collect();
        f.sort();
        f.dedup();
        f
    };
    let paths: Vec<String> = files
        .iter()
        .map(|f| format!(".fixtures/papers/{f}"))
        .collect();
    let refs: Vec<&str> = paths.iter().map(String::as_str).collect();
    let Some(l) = lib(&refs, no_model()).await else {
        return;
    };
    let id: BTreeMap<&str, &str> = files
        .iter()
        .map(String::as_str)
        .zip(l.ids.iter().map(String::as_str))
        .collect();
    let (mut located, mut found, mut n) = (0usize, 0usize, 0usize);
    for c in g.case.iter().filter(|c| c.answerable) {
        n += 1;
        let paper = id[c.paper.as_str()];
        let at: Option<Located> = serde_json::from_value(
            l.ok(
                "knowledge.locate",
                json!({ "paper": paper, "quote": c.passage, "page": c.page }),
            )
            .await,
        )
        .unwrap();
        match at {
            Some(a) if a.page == c.page => located += 1,
            other => eprintln!(
                "not located on p{}: {:?} — {}",
                c.page,
                other.map(|a| a.page),
                c.passage
            ),
        }
        let r: PassageResults = serde_json::from_value(
            l.ok(
                "knowledge.search",
                json!({ "query": c.q, "scope": { "papers": [paper] }, "limit": 10 }),
            )
            .await,
        )
        .unwrap();
        if r.hits
            .iter()
            .any(|h| h.passage.pages[0] <= c.page && c.page <= h.passage.pages[1])
        {
            found += 1;
        } else {
            eprintln!("not in the first 10: {}", c.q);
        }
    }
    let located = located as f32 / n as f32;
    let recall = found as f32 / n as f32;
    eprintln!("golden chat: located {located:.2}, recall@10 {recall:.2} ({n} questions)");
    assert!(located >= g.least.located, "located {located:.2}");
    assert!(recall >= g.least.recall10, "recall@10 {recall:.2}");
}

/// `EP_LLM_DIR=… cargo test -p ep-knowledge --release --test golden_chat -- --ignored --nocapture`
#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs the real model (EP_LLM_DIR)"]
async fn golden_answers_with_the_real_model() {
    use ep_knowledge::contract::{ChatTurn, TurnStatus};
    let g = golden();
    let Some(model) = common::real_model() else {
        return;
    };
    let mut files: Vec<String> = g.case.iter().map(|c| c.paper.clone()).collect();
    files.sort();
    files.dedup();
    let paths: Vec<String> = files
        .iter()
        .map(|f| format!(".fixtures/papers/{f}"))
        .collect();
    let refs: Vec<&str> = paths.iter().map(String::as_str).collect();
    let Some(l) = lib(&refs, model).await else {
        return;
    };
    let id: BTreeMap<&str, &str> = files
        .iter()
        .map(String::as_str)
        .zip(l.ids.iter().map(String::as_str))
        .collect();
    let (mut cited, mut words, mut answerable, mut refused, mut not) = (0, 0, 0, 0, 0);
    for c in &g.case {
        let t0 = std::time::Instant::now();
        let t: ChatTurn = serde_json::from_value(
            l.ok(
                "knowledge.paper_chat",
                json!({ "question": c.q, "scope": { "papers": [id[c.paper.as_str()]] } }),
            )
            .await,
        )
        .unwrap();
        let ms = t0.elapsed().as_millis();
        if c.answerable {
            answerable += 1;
            let on_page = t.cites.iter().any(|x| x.page == c.page);
            let low = t.answer.to_lowercase();
            let has = c
                .expect
                .iter()
                .all(|e| e.split('|').any(|a| low.contains(&a.to_lowercase())));
            cited += usize::from(on_page);
            words += usize::from(has);
            println!(
                "{} {} {ms} ms {:?} p{:?} — {} → {}",
                if on_page { "ok " } else { "MISS" },
                if has { "words" } else { "-----" },
                t.status,
                t.cites.iter().map(|x| x.page).collect::<Vec<_>>(),
                c.q,
                t.answer
            );
        } else {
            not += 1;
            let ok = t.status == TurnStatus::CannotAnswer;
            refused += usize::from(ok);
            println!(
                "{} {ms} ms {:?} — {} → {}",
                if ok { "ok  " } else { "MISS" },
                t.status,
                c.q,
                t.answer
            );
        }
    }
    let cites_page = cited as f32 / answerable as f32;
    let has_words = words as f32 / answerable as f32;
    let cannot = refused as f32 / not as f32;
    println!(
        "golden chat with the model: cites the page {cites_page:.2}, expected words {has_words:.2}, cannot answer {cannot:.2}"
    );
    assert!(
        cites_page >= g.least.cites_page,
        "cites the page {cites_page:.2}"
    );
    assert!(cannot >= g.least.cannot_answer, "cannot answer {cannot:.2}");
}
