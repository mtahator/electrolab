//! Outside sources when the paper cannot answer (KNO.6): only when the person allows the network
//! and asks for it, answered from abstracts only and labelled, from recorded scholarly sources.

mod common;

use std::sync::Arc;

use common::{lib, root};
use ep_inference::{Inference, Replay};
use ep_knowledge_adapter_scholar::Recorded;
use ep_knowledge_contract::{ChatTurn, TurnStatus};
use serde_json::json;

const PAPER: &str = ".fixtures/papers/arxiv-2111.12066v2.pdf";
/// A golden question the paper cannot answer.
const UNANSWERABLE: &str = "Which quantum computer was used to train the networks?";

#[tokio::test]
async fn the_paper_cannot_answer_then_outside_sources_are_asked_only_when_allowed() {
    let replay = Replay::new()
        .on("chat.step", r#"{"do":"answer"}"#)
        .on("chat.answer", "The paper does not say.")
        .on(
            "chat.outside",
            "Quantum annealers have been used to train small neural networks [1].",
        );
    let Some(l) = lib(&[PAPER], Inference::with_backend(Arc::new(replay))).await else {
        return;
    };
    let recorded = Arc::new(Recorded::new(root().join("fixtures/replay/scholar")));
    l.knowledge
        .use_scholar(recorded.clone(), Some(l.dir.path().join("knowledge.json")));
    let scope = json!({ "papers": [l.ids[0]] });
    let ask =
        |outside: bool| json!({ "scope": scope, "question": UNANSWERABLE, "outside": outside });
    let turn = |v| serde_json::from_value::<ChatTurn>(v).unwrap();

    // The network is off: the paper's answer only, nothing asked.
    let t = turn(l.ok("knowledge.paper_chat", ask(true)).await);
    assert_eq!(t.status, TurnStatus::CannotAnswer);
    assert_eq!((t.outside.len(), recorded.asked().len()), (0, 0));

    // Allowed, but not asked for: still the paper's answer only.
    l.ok("knowledge.set_network", json!({ "allowed": true }))
        .await;
    let t = turn(l.ok("knowledge.paper_chat", ask(false)).await);
    assert_eq!(t.status, TurnStatus::CannotAnswer);
    assert_eq!(recorded.asked().len(), 0);

    // Allowed and asked for: answered from the abstracts, labelled, with each source.
    let t = turn(l.ok("knowledge.paper_chat", ask(true)).await);
    println!("asked {:?}", recorded.asked());
    assert_eq!(t.status, TurnStatus::Outside, "{t:?}");
    assert!(t.cites.is_empty(), "nothing is cited from the paper");
    assert_eq!(t.outside.len(), 1);
    assert!(t.outside[0].title.contains("Quantum"), "{:?}", t.outside);
    assert_eq!(t.outside[0].source, "open_alex");
    // Only the question's words were sent.
    assert!(
        recorded
            .asked()
            .iter()
            .all(|u| u.contains("quantum") && !u.contains("2111"))
    );
}
