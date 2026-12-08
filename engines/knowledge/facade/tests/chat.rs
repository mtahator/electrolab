//! Chatting with papers through the bus (KNO.5): real documents, recorded model replies.

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]

mod common;

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use common::{MANUAL, REPORT, lib, no_model};
use ep_inference::{Inference, Prepared, Replay};
use ep_knowledge::contract::{Chat, ChatInfo, ChatTurn, Passage, Tool, TurnStatus};
use serde_json::{Value, json};

/// The evidence lines the model was shown: `(n, text)`.
fn shown(p: &Prepared) -> Vec<(u32, String)> {
    p.messages
        .iter()
        .flat_map(|m| m.content.lines())
        .filter_map(|l| {
            let l = l.strip_prefix('[')?;
            let (n, rest) = l.split_once(']')?;
            Some((n.parse().ok()?, rest.to_string()))
        })
        .collect()
}

fn turn(v: Value) -> ChatTurn {
    serde_json::from_value(v).unwrap()
}

#[tokio::test]
async fn an_answer_cites_what_it_was_shown_and_wrong_numbers_are_taken_out() {
    let replay =
        Replay::new()
            .on("chat.step", r#"{"do":"answer"}"#)
            .on_with("chat.answer", None, |p| {
                let n = shown(p)[0].0;
                format!("The manual explains this [{n}]. It costs 987654 euros [{n}]. Also [99].")
            });
    let Some(l) = lib(&[MANUAL], Inference::with_backend(Arc::new(replay))).await else {
        return;
    };
    let t = turn(
        l.ok(
            "knowledge.paper_chat",
            json!({ "question": "How do I clean the grinder?", "scope": { "papers": [l.ids[0]] } }),
        )
        .await,
    );
    assert_eq!(t.status, TurnStatus::Partly, "{t:?}");
    assert!(!t.answer.contains("987654"), "{}", t.answer);
    assert_eq!(t.cites.len(), 1, "[99] was never shown");
    assert!(!t.cites[0].numbers_ok);
    assert_ne!(t.cites[0].quads.len(), 0);
    assert!(t.cites[0].page >= 1);
}

#[tokio::test]
async fn the_model_can_look_for_exact_words_before_it_answers() {
    let steps = Arc::new(AtomicUsize::new(0));
    let s = steps.clone();
    let Some(probe) = lib(&[MANUAL], no_model()).await else {
        return;
    };
    let ps: Vec<Passage> = serde_json::from_value(
        probe
            .ok("knowledge.passages", json!({ "paper": probe.ids[0] }))
            .await,
    )
    .unwrap();
    let word = ps
        .last()
        .unwrap()
        .text
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| w.len() > 6)
        .max_by_key(|w| w.len())
        .unwrap()
        .to_string();
    let w = word.clone();
    let replay = Replay::new()
        .on_with("chat.step", None, move |_| {
            if s.fetch_add(1, Ordering::SeqCst) == 0 {
                json!({ "do": "find_in_paper", "words": [w] }).to_string()
            } else {
                r#"{"do":"answer"}"#.into()
            }
        })
        .on_with("chat.answer", None, |p| {
            let last = shown(p).last().unwrap().0;
            format!("It is said there [{last}].")
        });
    let Some(l) = lib(&[MANUAL], Inference::with_backend(Arc::new(replay))).await else {
        return;
    };
    let t = turn(
        l.ok(
            "knowledge.paper_chat",
            json!({ "question": "How do I clean the grinder?", "scope": { "papers": [l.ids[0]] } }),
        )
        .await,
    );
    assert_eq!(t.steps.len(), 1, "{t:?}");
    assert_eq!(t.steps[0].tool, Tool::FindInPaper);
    assert!(t.steps[0].hits > 0, "{word}");
    assert_eq!(t.status, TurnStatus::Supported);
    assert!(t.cites[0].passage.is_none(), "an exact hit, not a passage");
    assert!(
        t.cites[0]
            .quote
            .to_lowercase()
            .contains(&word.to_lowercase())
    );
}

#[tokio::test]
async fn what_the_papers_do_not_say_is_said_and_never_filled_in() {
    // The step model gives up; the answer model, reading the passages again, says so too.
    let replay = Replay::new()
        .on("chat.step", r#"{"do":"cannot_answer"}"#)
        .on("chat.answer", "The paper does not say.");
    let Some(l) = lib(&[MANUAL], Inference::with_backend(Arc::new(replay))).await else {
        return;
    };
    let t = turn(
        l.ok(
            "knowledge.paper_chat",
            json!({ "question": "Which grinder setting suits Turkish coffee?", "scope": { "papers": [l.ids[0]] } }),
        )
        .await,
    );
    assert_eq!(t.status, TurnStatus::CannotAnswer);
    assert_eq!(t.answer, "The paper does not say.");
    assert_eq!(t.cites.len(), 0);
    // Nothing in the papers names it: no model is asked at all.
    let t = turn(
        l.ok(
            "knowledge.paper_chat",
            json!({ "question": "zygomorphic xylophones", "scope": { "papers": [l.ids[0]] } }),
        )
        .await,
    );
    assert_eq!(t.status, TurnStatus::CannotAnswer);
    assert!(t.model.is_none());
}

#[tokio::test]
async fn chats_are_kept_go_on_with_their_history_and_can_be_renamed_and_removed() {
    let replay =
        Replay::new()
            .on("chat.step", r#"{"do":"answer"}"#)
            .on_with("chat.answer", None, |p| format!("Yes [{}].", shown(p)[0].0));
    let r = replay.clone();
    let Some(l) = lib(&[MANUAL, REPORT], Inference::with_backend(Arc::new(replay))).await else {
        return;
    };
    let scope = json!({ "papers": [l.ids[0], l.ids[1]] });
    l.ok(
        "knowledge.paper_chat",
        json!({ "question": "What is the grinder for?", "scope": scope }),
    )
    .await;
    let list: Vec<ChatInfo> =
        serde_json::from_value(l.ok("knowledge.chats", json!({})).await).unwrap();
    assert_eq!(list.len(), 1);
    let id = list[0].id.clone();
    assert_eq!(list[0].title, "What is the grinder for?");
    l.ok(
        "knowledge.paper_chat",
        json!({ "chat": id, "question": "And how is it cleaned?" }),
    )
    .await;
    let requests = r.seen();
    let answer_req = requests
        .iter()
        .rev()
        .find(|p| p.task == "chat.answer")
        .unwrap();
    assert!(
        answer_req
            .messages
            .iter()
            .any(|m| m.content.contains("What is the grinder for?")),
        "the history goes with the question"
    );
    let c: Chat =
        serde_json::from_value(l.ok("knowledge.chat", json!({ "id": id })).await).unwrap();
    assert_eq!(c.turns.len(), 2);
    assert_eq!(
        c.scope.papers.as_ref().unwrap().len(),
        2,
        "the scope is fixed"
    );
    // Papers of both are shown with their titles.
    assert!(
        answer_req
            .messages
            .iter()
            .any(|m| m.content.contains(", p. "))
    );
    l.ok(
        "knowledge.rename_chat",
        json!({ "id": id, "title": "Grinder" }),
    )
    .await;
    let about: Vec<ChatInfo> = serde_json::from_value(
        l.ok(
            "knowledge.chats",
            json!({ "scope": { "papers": [l.ids[1]] } }),
        )
        .await,
    )
    .unwrap();
    assert_eq!(about[0].title, "Grinder");
    l.ok("knowledge.remove_chat", json!({ "id": id })).await;
    assert_eq!(l.ok("knowledge.chats", json!({})).await, json!([]));
    let gone = l
        .call(
            "knowledge.paper_chat",
            json!({ "chat": id, "question": "x" }),
        )
        .await;
    assert!(gone.is_err());
}

#[tokio::test]
async fn without_a_model_the_passages_found_are_given_as_unsupported() {
    let Some(l) = lib(&[MANUAL], no_model()).await else {
        return;
    };
    let t = turn(
        l.ok(
            "knowledge.paper_chat",
            json!({ "question": "How do I clean the burrs?", "scope": { "papers": [l.ids[0]] } }),
        )
        .await,
    );
    assert_eq!(t.status, TurnStatus::Unsupported);
    assert!(!t.cites.is_empty() && t.cites.len() <= 3);
    assert!(t.model.is_none());
}

#[tokio::test]
async fn an_answer_is_seen_while_it_is_made() {
    let replay =
        Replay::new()
            .on("chat.step", r#"{"do":"answer"}"#)
            .on_with("chat.answer", None, |p| {
                format!("It grinds coffee beans evenly [{}].", shown(p)[0].0)
            });
    let Some(l) = lib(&[MANUAL], Inference::with_backend(Arc::new(replay))).await else {
        return;
    };
    let mut sub = l.bus.events().subscribe("knowledge.chatting");
    let t = turn(
        l.ok(
            "knowledge.paper_chat",
            json!({ "question": "What is the grinder for?", "scope": { "papers": [l.ids[0]] }, "stream": { "id": "s1" } }),
        )
        .await,
    );
    let mut steps = vec![];
    while let Ok(Some(e)) = tokio::time::timeout(std::time::Duration::from_millis(200), async {
        match sub.recv().await {
            ep_bus::Recv::Event(e) => Some(e),
            _ => None,
        }
    })
    .await
    {
        assert_eq!(e.data["id"], "s1");
        steps.push(e.data["step"].as_str().unwrap().to_string());
        if e.data["step"] == "done" {
            assert_eq!(e.data["turn"]["answer"], json!(t.answer));
            break;
        }
    }
    assert_eq!(steps.first().map(String::as_str), Some("searching"));
    assert!(steps.contains(&"answering".to_string()));
    assert_eq!(steps.last().map(String::as_str), Some("done"));
}
