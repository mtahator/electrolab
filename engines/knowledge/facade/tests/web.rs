//! Web beside the papers (design §17.18, CONTRACT *Chatting* 5–6): only when Web is on and the
//! network allowed, only the question's words sent; web texts numbered after the passages, cited
//! apart from them; a Markdown answer keeps its shape and what cites nothing is counted.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use std::sync::Arc;

use common::{lib, root};
use ep_inference::{Inference, Prepared, Replay};
use ep_knowledge_adapter_scholar::Recorded;
use ep_knowledge_contract::{ChatTurn, TurnStatus};
use serde_json::json;

const PAPER: &str = ".fixtures/papers/arxiv-2111.12066v2.pdf";
const QUESTION: &str = "What is a physics-informed neural network? Answer as a short list.";

/// The number of the first evidence line holding `needle` (`[n] …`).
fn number_of(p: &Prepared, needle: &str) -> Option<u32> {
    p.messages
        .iter()
        .flat_map(|m| m.content.lines())
        .filter(|l| l.contains(needle))
        .find_map(|l| l.strip_prefix('[')?.split_once(']')?.0.parse().ok())
}

#[tokio::test]
async fn web_texts_are_numbered_after_the_passages_and_cited_apart() {
    let replay = Replay::new()
        .on("chat.step", r#"{"do":"answer"}"#)
        .on_with("chat.answer", None, |p| {
            let web = number_of(p, "(web: Wikipedia");
            let paper = p
                .messages
                .iter()
                .flat_map(|m| m.content.lines())
                .find(|l| l.starts_with('[') && !l.contains("(web:"))
                .and_then(|l| l[1..].split_once(']')?.0.parse::<u32>().ok())
                .unwrap_or(1);
            match web {
                Some(w) => format!(
                    "**In short:**\n\n- The paper trains networks with the physics in the loss [{paper}].\n- They embed physical laws in the training of a network [{w}].\n- Nothing else is known about them.\n\n```python\nloss = data + 0.1 * physics\n```"
                ),
                None => format!("The paper trains networks with the physics in the loss [{paper}]."),
            }
        });
    let Some(l) = lib(&[PAPER], Inference::with_backend(Arc::new(replay))).await else {
        return;
    };
    let recorded = Arc::new(Recorded::new(root().join("fixtures/replay/scholar")));
    l.knowledge
        .use_scholar(recorded.clone(), Some(l.dir.path().join("knowledge.json")));
    let scope = json!({ "papers": [l.ids[0]] });
    let ask = |web: bool| json!({ "scope": scope, "question": QUESTION, "web": web });
    let turn = |v| serde_json::from_value::<ChatTurn>(v).unwrap();

    // Web on, but the network is off: the papers only, nothing asked.
    let t = turn(l.ok("knowledge.paper_chat", ask(true)).await);
    assert!(t.web.is_empty() && recorded.asked().is_empty(), "{t:?}");
    assert_eq!(t.status, TurnStatus::Supported, "{t:?}");

    // Network allowed, Web off: still nothing asked.
    l.ok("knowledge.set_network", json!({ "allowed": true }))
        .await;
    let t = turn(l.ok("knowledge.paper_chat", ask(false)).await);
    assert!(t.web.is_empty() && recorded.asked().is_empty());

    // Web on: Wikipedia and scholarly abstracts beside the passages.
    let t = turn(l.ok("knowledge.paper_chat", ask(true)).await);
    println!("asked {:?}", recorded.asked());
    assert_eq!(t.web.len(), 1, "{t:?}");
    let w = &t.web[0];
    assert_eq!(w.source, "Wikipedia");
    assert_eq!(w.title, "Physics-informed neural networks");
    assert_eq!(
        w.url.as_deref(),
        Some("https://en.wikipedia.org/wiki/Physics-informed_neural_networks")
    );
    assert!(w.quote.starts_with("Physics-informed neural networks"));
    // Numbered after every passage, and apart from the paper's cites.
    assert!(
        t.cites.iter().all(|c| c.n < w.n) && !t.cites.is_empty(),
        "{t:?}"
    );
    // The Markdown is kept; the item citing nothing is counted and the turn is partly supported.
    assert!(
        t.answer.contains("\n- They embed physical laws"),
        "{}",
        t.answer
    );
    assert!(
        t.answer
            .contains("```python\nloss = data + 0.1 * physics\n```")
    );
    assert_eq!(t.uncited, 1);
    assert_eq!(t.status, TurnStatus::Partly);
    // Only the question's words were sent, to Wikipedia among others.
    let asked = recorded.asked();
    assert!(asked.iter().any(|u| u.contains("wikipedia.org")));
    assert!(
        asked
            .iter()
            .all(|u| u.contains("physics") && !u.contains("2111") && !u.contains("short"))
    );
}
