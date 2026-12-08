//! Narrow judges (KNO.10): a grade becomes yes or no at the asset's threshold; agreement with the
//! hand labels is measured with the real model (`--ignored`, `EP_LLM_DIR`).

mod common;

use std::sync::Arc;

use common::{lib, no_model, real_model, root};
use ep_inference::{Inference, Replay};
use ep_knowledge_contract::Verdict;
use serde_json::json;

macro_rules! verdict {
    ($v:expr $(,)?) => {
        serde_json::from_value::<Verdict>($v).unwrap()
    };
}

#[tokio::test]
async fn a_grade_becomes_yes_or_no_at_the_threshold() {
    let replay = Replay::new()
        .on_with("judge.answers_question", None, |p| {
            let asked = p
                .messages
                .iter()
                .map(|m| m.content.as_str())
                .collect::<String>();
            if asked.contains("optimizer") {
                r#"{"grade":3}"#
            } else {
                r#"{"grade":1}"#
            }
            .to_string()
        })
        .on("judge.is_definition", r#"{"grade":2}"#);
    let Some(l) = lib(&[], Inference::with_backend(Arc::new(replay))).await else {
        return;
    };
    let v = verdict!(
        l.ok("knowledge.judge", json!({ "judge": "answers_question", "text": "Trained with Adam.", "about": "Which optimizer?" }))
            .await,
    );
    assert!(
        v.yes && (v.score - 1.0).abs() < 1e-6 && v.version == 1,
        "{v:?}"
    );
    let v = verdict!(
        l.ok("knowledge.judge", json!({ "judge": "answers_question", "text": "Three layers.", "about": "How many epochs?" }))
            .await,
    );
    assert!(!v.yes && v.score < v.threshold);
    let v = verdict!(l.ok("knowledge.judge", json!({ "judge": "is_definition", "text": "MPC (model predictive control).", "about": "MPC" })).await);
    assert!(v.yes, "2 of 3 reaches 0.66");
    let e = l
        .call(
            "knowledge.judge",
            json!({ "judge": "nope", "text": "a", "about": "b" }),
        )
        .await
        .unwrap_err();
    assert!(format!("{e:?}").contains("unknown_judge"));
}

#[tokio::test]
async fn without_a_model_a_judge_says_so() {
    let Some(l) = lib(&[], no_model()).await else {
        return;
    };
    assert!(
        l.call(
            "knowledge.judge",
            json!({ "judge": "supports_claim", "text": "a", "about": "b" })
        )
        .await
        .is_err()
    );
}

#[derive(serde::Deserialize)]
struct Labels {
    case: Vec<Case>,
}
#[derive(serde::Deserialize)]
struct Case {
    about: String,
    text: String,
    yes: bool,
}

#[tokio::test]
#[ignore = "needs a model (EP_LLM_DIR)"]
async fn judges_agree_with_the_labels() {
    let Some(inference) = real_model() else {
        return;
    };
    let Some(l) = lib(&[], inference).await else {
        return;
    };
    let mut all = (0, 0);
    for judge in ["answers_question", "supports_claim", "is_definition"] {
        let raw = std::fs::read_to_string(
            root().join(format!("engines/knowledge/judges/{judge}.labels.toml")),
        )
        .unwrap();
        let labels: Labels = toml::from_str(&raw).unwrap();
        let mut agree = 0;
        for c in &labels.case {
            let v = verdict!(
                l.ok(
                    "knowledge.judge",
                    json!({ "judge": judge, "text": c.text, "about": c.about })
                )
                .await
            );
            if v.yes == c.yes {
                agree += 1;
            } else {
                println!(
                    "DISAGREE {judge}: {} | {} → {} ({})",
                    c.about, c.text, v.yes, v.score
                );
            }
        }
        println!("{judge}: {agree}/{} agree", labels.case.len());
        all.0 += agree;
        all.1 += labels.case.len();
    }
    #[allow(clippy::cast_precision_loss)]
    let rate = all.0 as f32 / all.1 as f32;
    println!("judges agree with the labels: {rate:.2}");
    assert!(rate >= 0.8, "{rate}");
}
