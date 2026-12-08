//! The search budget of KNO.3: words and meaning over 100 000 passages, fused, in < 50 ms.
//! Run in a release build: `cargo test -p ep-knowledge-adapter-tantivy --release --test budget -- --ignored --nocapture`.

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss
)]

use std::time::Instant;

use ep_knowledge_adapter_tantivy::Tantivy;
use ep_knowledge_core::fuse::rrf;
use ep_knowledge_core::index::{ExactVectors, TextDoc, TextIndex, VectorIndex, hash_vector};

const PASSAGES: usize = 100_000;
const PAPERS: usize = 10;
const DIM: usize = 384;

/// Words drawn from a vocabulary of 20 000, the way papers repeat common ones.
fn text(seed: &mut u64) -> String {
    let mut out = vec![];
    for _ in 0..110 {
        *seed ^= *seed << 13;
        *seed ^= *seed >> 7;
        *seed ^= *seed << 17;
        let r = (*seed % 1_000_000) as f64 / 1_000_000.0;
        let w = (r * r * 20_000.0) as usize;
        out.push(format!("w{w}"));
    }
    out.join(" ")
}

#[test]
#[ignore = "release build; about a minute to make the index"]
fn search_over_100k_passages_is_within_budget() {
    let ix = Tantivy::in_memory().unwrap();
    let mut vectors = ExactVectors::new();
    let mut seed = 0x2545_f491_4f6c_dd1d_u64;
    let per = PASSAGES / PAPERS;
    for p in 0..PAPERS {
        let paper = format!("p{p}");
        let docs: Vec<TextDoc> = (0..per)
            .map(|n| TextDoc {
                id: format!("{paper}/{n}"),
                paper: paper.clone(),
                text: text(&mut seed),
                section: "Results".into(),
            })
            .collect();
        let v: Vec<Vec<f32>> = docs.iter().map(|d| hash_vector(&d.text, DIM)).collect();
        let ids: Vec<String> = docs.iter().map(|d| d.id.clone()).collect();
        ix.put(&paper, &docs).unwrap();
        vectors.put(&paper, &ids, &v);
    }
    assert_eq!(vectors.len(), PASSAGES);
    let queries = ["w12 w340 w5", "w1999 w77", "w3 w4 w5 w6 w7 w8", "w15000 w2"];
    let mut worst = 0f64;
    let mut total = 0f64;
    for round in 0..5 {
        for q in queries {
            let t = Instant::now();
            let a = ix.search(q, None, 100).unwrap();
            let b = vectors.search(&hash_vector(q, DIM), None, 100);
            let f = rrf(&a, &b);
            let ms = t.elapsed().as_secs_f64() * 1000.0;
            assert!(f.len() > 1);
            if round > 0 {
                worst = worst.max(ms);
                total += ms;
            }
        }
    }
    let mean = total / (4.0 * queries.len() as f64);
    eprintln!("100k passages: mean {mean:.1} ms, worst {worst:.1} ms");
    assert!(worst < 50.0, "worst {worst:.1} ms");
}
