//! Where a term is defined and used (KNO.9), on a real paper.

mod common;

use common::{lib, no_model};
use ep_knowledge_contract::TermUsage;
use serde_json::json;

const PAPER: &str = ".fixtures/papers/arxiv-2111.12066v2.pdf";

#[tokio::test]
async fn a_term_is_found_with_its_written_out_form_page_by_page() {
    let Some(l) = lib(&[PAPER], no_model()).await else {
        return;
    };
    let u: TermUsage = serde_json::from_value(
        l.ok(
            "knowledge.term_usage",
            json!({ "paper": l.ids[0], "term": "MPC" }),
        )
        .await,
    )
    .unwrap();
    println!(
        "forms {:?}, total {}, pages {}, definitions {}, uses {}",
        u.forms,
        u.total,
        u.per_page.len(),
        u.definitions.len(),
        u.uses.len()
    );
    assert!(
        u.forms
            .iter()
            .any(|f| f.to_lowercase().contains("predictive")),
        "{:?}",
        u.forms
    );
    assert!(u.per_page.len() > 1 && u.total as usize >= u.per_page.len());
    let all: Vec<_> = u.definitions.iter().chain(&u.uses).collect();
    assert!(all.len() > 2);
    // Every place is on the page it names, with its quote holding what was found, in page order.
    for x in &all {
        assert!(x.quote.contains(&x.matched) && !x.quads.is_empty(), "{x:?}");
        assert!(u.per_page.iter().any(|p| p.page == x.page));
    }
    assert!(u.uses.windows(2).all(|w| w[0].page <= w[1].page));
    // Nothing comes from the list of references.
    assert!(u.uses.iter().all(|x| !x.quote.contains("J. Comput. Phys")));

    let e = l
        .call(
            "knowledge.term_usage",
            json!({ "paper": l.ids[0], "term": " " }),
        )
        .await
        .unwrap_err();
    assert!(format!("{e:?}").contains("nothing_to_find"));
}
