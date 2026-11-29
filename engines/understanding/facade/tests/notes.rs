//! Writing notes through the bus, on a real paper (Document engine) with recorded model replies
//! (Replay): formulas drawn, hints with the paper's symbols, Continue.
#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    clippy::items_after_statements
)]

use std::path::{Path, PathBuf};
use std::sync::Arc;

use ep_bus::{Bus, CommandError, Envelope};
use ep_document::{BlobAccess, Document};
use ep_inference::{Inference, Replay};
use ep_types::{BlobRef, Hash, MediaType};
use ep_understanding::Understanding;
use ep_understanding::contract::{Continuation, MathDrawn, MathWords};
use serde_json::{Value, json};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

struct OneFile(PathBuf);
impl BlobAccess for OneFile {
    fn path_of(&self, _hash: &Hash) -> Option<PathBuf> {
        Some(self.0.clone())
    }
    fn put(&self, _bytes: &[u8], _media_type: MediaType) -> std::io::Result<BlobRef> {
        Err(std::io::Error::other("read-only in this test"))
    }
}

fn bus_with(replay: Replay) -> Arc<Bus> {
    let bus = Arc::new(Bus::default());
    Inference::with_backend(Arc::new(replay))
        .register(&bus)
        .unwrap();
    Understanding::new().register(&bus).unwrap();
    bus
}

/// The engines on one paper; `None` when `PDFium` or the paper is missing.
fn setup(replay: Replay) -> Option<(Arc<Bus>, BlobRef)> {
    let src = root().join(".fixtures/papers/arxiv-2111.12066v2.pdf");
    let dir = root().join(".natives/pdfium/bin");
    if !src.exists() || !dir.exists() {
        eprintln!("skipped: PDFium or the fixture paper is missing");
        return None;
    }
    static P: std::sync::OnceLock<Arc<dyn ep_document::Backend>> = std::sync::OnceLock::new();
    let pdf = P
        .get_or_init(|| ep_document::start_pdfium(&dir).unwrap())
        .clone();
    let bus = bus_with(replay);
    Document::new(Arc::new(OneFile(src.clone())), Some(pdf), None)
        .unwrap()
        .register(&bus)
        .unwrap();
    let bytes = std::fs::read(&src).unwrap();
    Some((
        bus,
        BlobRef {
            hash: Hash::of(&bytes),
            size: bytes.len() as u64,
            media_type: MediaType::pdf(),
        },
    ))
}

async fn call(bus: &Bus, command: &str, input: Value) -> Result<Value, CommandError> {
    bus.call(Envelope::new(command, input)).await
}

#[tokio::test]
async fn formulas_are_drawn_in_order_and_unknown_commands_named() {
    let bus = bus_with(Replay::new());
    let v = call(
        &bus,
        "understanding.math_markup",
        json!({ "formulas": [
            { "latex": "\\frac{a}{b}" },
            { "latex": "\\sum_i x_i", "display": true },
            { "latex": "\\foo + 1" },
        ] }),
    )
    .await
    .unwrap();
    let d: MathDrawn = serde_json::from_value(v).unwrap();
    assert_eq!(d.drawn.len(), 3);
    assert!(d.drawn[0].mathml.contains("<mfrac>"));
    assert!(d.drawn[1].mathml.starts_with("<math display=\"block\">"));
    assert_eq!(d.drawn[2].unknown, vec!["\\foo".to_owned()]);
    let many: Vec<Value> = (0..501).map(|_| json!({ "latex": "x" })).collect();
    let too_many = call(
        &bus,
        "understanding.math_markup",
        json!({ "formulas": many }),
    )
    .await;
    assert!(
        matches!(too_many, Err(CommandError::InvalidInput { .. })),
        "{too_many:?}"
    );
}

#[tokio::test]
async fn hints_without_a_paper_are_the_commands_alone() {
    let bus = bus_with(Replay::new());
    let v = call(&bus, "understanding.math_words", json!({}))
        .await
        .unwrap();
    let w: MathWords = serde_json::from_value(v).unwrap();
    assert!(w.commands.len() > 150);
    assert_eq!(w.paper.len(), 0);
    assert!(
        w.commands
            .iter()
            .any(|c| c.latex == "\\frac" && c.insert == "\\frac{#}{#}")
    );
}

#[tokio::test]
async fn the_papers_own_symbols_are_hints_with_their_page() {
    let Some((bus, file)) = setup(Replay::new()) else {
        return;
    };
    let v = call(&bus, "understanding.math_words", json!({ "file": file }))
        .await
        .unwrap();
    let w: MathWords = serde_json::from_value(v).unwrap();
    assert!(!w.paper.is_empty(), "the paper defines symbols");
    assert!(w.paper.len() <= 200);
    for s in &w.paper {
        assert!(s.page >= 1 && !s.meaning.is_empty(), "{s:?}");
        assert!(s.preview.starts_with("<math"), "{s:?}");
    }
    let mut latex: Vec<&str> = w.paper.iter().map(|s| s.latex.as_str()).collect();
    latex.sort_unstable();
    let n = latex.len();
    latex.dedup();
    assert_eq!(latex.len(), n, "each symbol once");
}

#[tokio::test]
async fn continue_reads_the_notes_and_the_paper_as_data_and_writes_nothing() {
    let replay = Replay::new().on(
        "notes.continue",
        "The agent's decisions are modelled as a Markov Decision Process with states, actions and rewards. Then",
    );
    let Some((bus, file)) = setup(replay.clone()) else {
        return;
    };
    let before = "The planning here uses a Markov Decision Process [p. 5](loc:5/300) and the agent";
    let v = call(
        &bus,
        "understanding.continue_notes",
        json!({ "file": file, "before": before, "after": "\n\nNext section", "stream": { "id": "c1" } }),
    )
    .await
    .unwrap();
    let c: Continuation = serde_json::from_value(v).unwrap();
    // A whole sentence, joined to the notes with a space.
    assert!(c.text.starts_with(" The agent's"), "{:?}", c.text);
    assert!(c.text.ends_with("rewards."), "{:?}", c.text);
    assert!(
        c.evidence
            .first()
            .is_some_and(|e| e.quote.contains("Markov Decision Process")),
        "the closest passage first: {:?}",
        c.evidence
    );
    assert!(c.evidence.len() <= 5);
    let asked = replay
        .seen()
        .into_iter()
        .find(|p| p.task == "notes.continue")
        .unwrap();
    assert!(
        !asked.messages[0].content.contains("planning"),
        "the notes are not instructions"
    );
    let data = &asked.messages[1].content;
    assert!(data.contains("--- DATA"));
    assert!(data.contains("Notes before the cursor:\nThe planning here"));
    assert!(data.contains("Notes after the cursor:"));
    assert!(data.contains("Passages from the PDF:\n[1] "), "{data}");
}

#[tokio::test]
async fn nothing_to_continue_without_words() {
    let bus = bus_with(Replay::new());
    let file = BlobRef {
        hash: Hash::of(b"none"),
        size: 4,
        media_type: MediaType::pdf(),
    };
    let r = call(
        &bus,
        "understanding.continue_notes",
        json!({ "file": file, "before": "  \n# " }),
    )
    .await;
    match r {
        Err(CommandError::Failed { kind, .. }) => assert_eq!(kind, "nothing_to_continue"),
        other => panic!("{other:?}"),
    }
}
