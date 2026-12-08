//! Provenance (PRV.1–2): chat questions and answers, explanations and annotation changes are kept
//! with their model, prompts and sources; the person reads them per paper, corrects and deletes them.

mod common;

use std::sync::Arc;
use std::time::Duration;

use common::{lib, root};
use ep_bus::{CommandError, Envelope};
use ep_inference::{Inference, Replay};
use ep_workspace_contract::{Provenance, ProvenanceKind};
use serde_json::json;

const PAPER: &str = ".fixtures/papers/arxiv-2111.12066v2.pdf";

fn entries(v: serde_json::Value) -> Vec<Provenance> {
    serde_json::from_value(v).unwrap_or_default()
}

#[tokio::test]
async fn every_ai_output_and_annotation_change_is_kept_and_can_be_corrected_and_deleted() {
    let replay = Replay::new().on("chat.step", r#"{"do":"answer"}"#).on(
        "chat.answer",
        "The authors start from physics-informed neural networks [1].",
    );
    let Some(l) = lib(&[PAPER], Inference::with_backend(Arc::new(replay))).await else {
        return;
    };
    let _ = root();
    let paper = l.ids[0].clone();
    let history = || async { entries(l.ok("knowledge.history", json!({ "paper": paper })).await) };

    // A chat answer: the question, and the answer with its model, prompts and passages.
    l.ok(
        "knowledge.paper_chat",
        json!({ "scope": { "papers": [paper] }, "question": "Which architecture do the authors start from?", "outside": false }),
    )
    .await;
    let h = history().await;
    let answer = h
        .iter()
        .find(|p| p.kind == ProvenanceKind::Answer)
        .expect("an answer");
    let question = h
        .iter()
        .find(|p| p.kind == ProvenanceKind::Question)
        .expect("a question");
    assert!(question.text.contains("architecture"));
    assert_eq!(answer.model.as_deref(), Some("replay"));
    assert!(answer.assets.iter().any(|a| a == "chat.answer@1"));
    assert!(
        !answer.sources.is_empty()
            && answer
                .sources
                .iter()
                .all(|s| s.page > 0 && !s.quote.is_empty())
    );
    assert!(h[0].at_ms >= h[1].at_ms, "newest first");

    // An explanation, as the Understanding engine announces it.
    l.bus.events().publish(
        "understanding.explained",
        json!({ "paper": paper, "page": 2, "kind": "selection", "about": "PINN", "text": "A network trained with the physics as a loss.", "model": "replay", "sources": [{ "page": 2, "quote": "physics-informed neural networks" }] }),
        9_000_000_000_000,
    );
    // An annotation added by the person.
    let ann = json!({
        "id": "ep-1", "page": 3, "kind": "highlight",
        "rect": { "page": 3, "x0": 100.0, "y0": 120.0, "x1": 220.0, "y1": 134.0 },
        "quads": [{ "page": 3, "p": [{ "x": 100.0, "y": 120.0 }, { "x": 220.0, "y": 120.0 }, { "x": 220.0, "y": 134.0 }, { "x": 100.0, "y": 134.0 }] }],
        "paths": [], "color": "#ffd400", "opacity": 1.0, "width": 1.5, "body": "", "text": "control-oriented models",
        "resolved": false, "created_ms": 0, "modified_ms": 0, "pristine": false
    });
    l.ok(
        "document.annotations_apply",
        json!({ "paper": paper, "ops": [{ "op": "add", "annotation": ann }] }),
    )
    .await;
    let mut h = vec![];
    // Up to 20 s: the listener runs beside other test binaries in the release check.
    for _ in 0..400 {
        h = history().await;
        if h.iter().any(|p| p.kind == ProvenanceKind::Explanation)
            && h.iter().any(|p| p.kind == ProvenanceKind::Annotation)
        {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    let ex = h
        .iter()
        .find(|p| p.kind == ProvenanceKind::Explanation)
        .expect("an explanation");
    assert!(
        ex.text.contains("PINN")
            && ex.model.as_deref() == Some("replay")
            && ex.sources[0].page == 2
    );
    let an = h
        .iter()
        .find(|p| p.kind == ProvenanceKind::Annotation)
        .expect("an annotation change");
    assert!(
        an.text.contains("added highlight on p. 3") && an.text.contains("control-oriented"),
        "{}",
        an.text
    );

    // Corrected: the person's words beside the original.
    let edited: Provenance = serde_json::from_value(
        l.ok(
            "knowledge.edit_memory",
            json!({ "id": answer.id, "text": "They start from a PINN." }),
        )
        .await,
    )
    .unwrap();
    assert_eq!(edited.edited.as_deref(), Some("They start from a PINN."));
    assert_eq!(edited.text, answer.text);

    // Deleted: asked first, then gone.
    let ids: Vec<&str> = h.iter().map(|p| p.id.as_str()).collect();
    let asked = l.call("knowledge.forget", json!({ "ids": ids })).await;
    let Err(CommandError::NeedsApproval { rule, .. }) = asked else {
        panic!("deleting asks first: {asked:?}")
    };
    let mut env = Envelope::new("knowledge.forget", json!({ "ids": ids }));
    env.approved.insert(rule);
    l.bus.call(env).await.unwrap();
    assert_eq!(history().await.len(), 0);
}
