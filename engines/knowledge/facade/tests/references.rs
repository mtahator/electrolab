//! A paper's references: known from the entry alone without the network, looked up in recorded
//! scholarly sources only when the person allows it, kept with the paper, and logged (KNO.7–8).

mod common;

use std::sync::Arc;

use common::{lib, no_model, root};
use ep_knowledge_adapter_scholar::Recorded;
use ep_knowledge_contract::{NetworkEntry, ReferenceEntry, ScholarName, Work};
use serde_json::{Value, json};

const PAPER: &str = ".fixtures/papers/arxiv-2111.12066v2.pdf";

fn entries(v: Value) -> Vec<ReferenceEntry> {
    serde_json::from_value(v).unwrap_or_default()
}

#[tokio::test]
async fn references_are_known_offline_and_looked_up_only_when_allowed() {
    let Some(l) = lib(&[PAPER], no_model()).await else {
        return;
    };
    let recorded = Arc::new(Recorded::new(root().join("fixtures/replay/scholar")));
    let setting = l.dir.path().join("knowledge.json");
    l.knowledge
        .use_scholar(recorded.clone(), Some(setting.clone()));
    let paper = &l.ids[0];

    // The list, from the paper alone.
    let refs = entries(
        l.ok("knowledge.references", json!({ "paper": paper }))
            .await,
    );
    assert!(refs.len() >= 15, "{}", refs.len());
    assert!(refs.iter().all(|r| {
        !r.resolved
            && r.work
                .as_ref()
                .is_some_and(|w| w.sources == [ScholarName::Entry])
    }));
    let raissi = refs
        .iter()
        .find(|r| r.text.contains("Raissi") && r.text.to_lowercase().contains("physics-informed"))
        .unwrap_or_else(|| panic!("{:#?}", refs.iter().map(|r| &r.text).collect::<Vec<_>>()));

    // Without the network: what the entry says; with it but not allowed: refused, nothing asked.
    let w: Work = serde_json::from_value(
        l.ok(
            "knowledge.resolve_reference",
            json!({ "paper": paper, "index": raissi.index }),
        )
        .await,
    )
    .unwrap();
    assert_eq!(w.sources, vec![ScholarName::Entry]);
    let e = l
        .call(
            "knowledge.resolve_reference",
            json!({ "paper": paper, "index": raissi.index, "network": true }),
        )
        .await
        .unwrap_err();
    assert!(format!("{e:?}").contains("network_off"), "{e:?}");
    assert_eq!(recorded.asked().len(), 0);

    // Allowed (and kept): looked up, enriched, kept with the paper.
    l.ok("knowledge.set_network", json!({ "allowed": true }))
        .await;
    assert!(std::fs::read_to_string(&setting).unwrap().contains("true"));
    let w: Work = serde_json::from_value(
        l.ok(
            "knowledge.resolve_reference",
            json!({ "paper": paper, "index": raissi.index, "network": true }),
        )
        .await,
    )
    .unwrap();
    assert_eq!(w.ids.doi.as_deref(), Some("10.1016/j.jcp.2018.10.045"));
    assert!(
        w.r#abstract.is_some() && w.sources.contains(&ScholarName::OpenAlex),
        "{w:?}"
    );
    assert!(!w.sources.contains(&ScholarName::Entry));
    let asked = recorded.asked().len();
    let refs = entries(
        l.ok("knowledge.references", json!({ "paper": paper }))
            .await,
    );
    let kept = refs.iter().find(|r| r.index == raissi.index).unwrap();
    assert!(kept.resolved && kept.work.as_ref().unwrap().r#abstract.is_some());
    // Asked again: from what is kept, not the network.
    l.ok(
        "knowledge.resolve_reference",
        json!({ "paper": paper, "index": raissi.index, "network": true }),
    )
    .await;
    assert_eq!(recorded.asked().len(), asked);

    // Citing and related papers.
    let citing: Vec<Work> = serde_json::from_value(
        l.ok("knowledge.citing", json!({ "work": w, "limit": 10 }))
            .await,
    )
    .unwrap();
    assert_eq!(citing[0].ids.arxiv.as_deref(), Some("2111.12066"));
    let related: Vec<Work> = serde_json::from_value(
        l.ok("knowledge.related", json!({ "work": w, "limit": 2 }))
            .await,
    )
    .unwrap();
    assert_eq!(related.len(), 2);

    // Every request is in the log; the person can see what was asked of whom.
    let log: Vec<NetworkEntry> =
        serde_json::from_value(l.ok("knowledge.network_log", json!({})).await).unwrap();
    assert!(log.len() >= asked, "{log:?}");
    assert!(
        log.iter()
            .any(|e| e.source == ScholarName::Crossref
                && e.url.contains("10.1016/j.jcp.2018.10.045"))
    );

    // Turned off again: refused.
    l.ok("knowledge.set_network", json!({ "allowed": false }))
        .await;
    assert!(
        l.call("knowledge.citing", json!({ "work": w }))
            .await
            .is_err()
    );
}

#[tokio::test]
async fn a_copy_is_fetched_only_when_it_is_open_access() {
    let Some(l) = lib(&[PAPER], no_model()).await else {
        return;
    };
    l.knowledge.use_scholar(
        Arc::new(Recorded::new(root().join("fixtures/replay/scholar"))),
        None,
    );
    l.ok("knowledge.set_network", json!({ "allowed": true }))
        .await;
    let closed = json!({ "work": { "title": "Closed", "links": { "pdf": "https://example.org/a.pdf" }, "open_access": false } });
    let e = l
        .call("knowledge.fetch_fulltext", closed)
        .await
        .unwrap_err();
    assert!(format!("{e:?}").contains("not_open_access"), "{e:?}");
    let missing = json!({ "work": { "title": "Gone", "links": { "pdf": "https://example.org/missing.pdf" }, "open_access": true } });
    assert!(l.call("knowledge.fetch_fulltext", missing).await.is_err());
}

/// KNO.8: how many references of the fixture papers are known from the entry alone (offline), with
/// an id (DOI or arXiv) or a title that the sources can be asked for (`--ignored`: every paper).
#[tokio::test]
#[ignore = "reads every fixture paper (slow)"]
async fn resolution_rate_on_the_fixture_papers() {
    let dir = root().join(".fixtures/papers");
    let mut files: Vec<String> = std::fs::read_dir(&dir)
        .unwrap()
        .flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x == "pdf"))
        .map(|e| format!(".fixtures/papers/{}", e.file_name().to_string_lossy()))
        .collect();
    files.sort();
    let names: Vec<&str> = files.iter().map(String::as_str).collect();
    let Some(l) = lib(&names, no_model()).await else {
        return;
    };
    let (mut all, mut with_id, mut with_title) = (0usize, 0usize, 0usize);
    for (f, paper) in files.iter().zip(&l.ids) {
        let refs = entries(
            l.ok("knowledge.references", json!({ "paper": paper }))
                .await,
        );
        let id = refs
            .iter()
            .filter(|r| {
                r.work
                    .as_ref()
                    .is_some_and(|w| w.ids.doi.is_some() || w.ids.arxiv.is_some())
            })
            .count();
        let title = refs
            .iter()
            .filter(|r| {
                r.work
                    .as_ref()
                    .is_some_and(|w| w.title.split_whitespace().count() >= 3)
            })
            .count();
        println!(
            "{f}: {} references, {id} with an id, {title} with a title",
            refs.len()
        );
        all += refs.len();
        with_id += id;
        with_title += title;
    }
    #[allow(clippy::cast_precision_loss)]
    let share = |n: usize| n as f32 / all.max(1) as f32;
    println!(
        "all: {all} references; with an id {:.2}; with a title {:.2}",
        share(with_id),
        share(with_title)
    );
    assert!(all > 200 && share(with_title) > 0.6);
}
