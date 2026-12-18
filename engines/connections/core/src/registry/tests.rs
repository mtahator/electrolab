#![allow(clippy::unwrap_used)]

use ep_connections_contract::pack::PackPage;
use ep_connections_contract::profile::{ParagraphRole, Profile, TextParagraph};

use super::*;
use crate::profile::{KnownNames, mentions, paper};

fn page(title: &str, id: u64, redirects: &[&str]) -> PackPage {
    PackPage {
        title: title.into(),
        page_id: id,
        revision: 1,
        url: String::new(),
        wikidata: None,
        sections: vec![],
        redirects: redirects.iter().map(|s| (*s).to_owned()).collect(),
        aliases: vec![],
        reason: String::new(),
    }
}

fn profile_of(n: u128, text: &str, known: &KnownNames) -> Profile {
    let t = ep_connections_contract::profile::PaperText {
        paper: paper(n),
        title: None,
        doi: None,
        paragraphs: vec![TextParagraph {
            n: 0,
            role: ParagraphRole::Method,
            section: "Method".into(),
            pages: [1, 1],
            text: text.into(),
        }],
        formulas: vec![],
        markers: vec![],
        references: vec![],
    };
    crate::profile::profile(&t, &[], known, 0)
}

#[test]
fn pack_pages_are_nodes_and_redirects_their_names() {
    let mut r = Registry::new();
    r.add_pack(
        "core",
        &[
            page("Kriging", 1, &["Gaussian process regression"]),
            page("Principal component analysis", 2, &["PCA"]),
            page("Proper orthogonal decomposition", 3, &[]),
        ],
    );
    assert_eq!(r.len(), 3);
    assert_eq!(r.find("Gaussian process regression"), r.find("kriging"));
    assert_ne!(
        r.find("Proper orthogonal decomposition"),
        r.find("principal component analysis")
    );
    assert_eq!(r.method_node(r.find("kriging").unwrap()).id, "wiki:1");
}

#[test]
fn a_pack_sentence_relates_two_pages() {
    let mut r = Registry::new();
    r.add_pack(
        "core",
        &[
            page("Finite element method", 1, &[]),
            page("Galerkin method", 2, &[]),
        ],
    );
    r.add_pack_relation(
        "Finite element method",
        "Galerkin method",
        Relation::SpecialCaseOf,
        "The finite element method is a special case of the Galerkin method.",
    );
    let (fem, gal) = (
        r.find("finite element method").unwrap(),
        r.find("galerkin method").unwrap(),
    );
    assert_eq!(r.between(fem, gal).unwrap().0, Relation::SpecialCaseOf);
    assert_eq!(r.between(gal, fem).unwrap().0, Relation::GeneralisationOf);
}

#[test]
fn mentions_of_two_papers_meet_on_one_node() {
    let mut r = Registry::new();
    let a = profile_of(
        1,
        "We apply the boundary element method to the disk. The boundary element method is fast.",
        &r.known(),
    );
    let b = profile_of(
        2,
        "Boundary-element methods need only the boundary. A boundary element method is used.",
        &r.known(),
    );
    for p in [&a, &b] {
        for m in &p.mentions {
            r.add_mention(p.paper, m);
        }
    }
    let i = r.find("boundary element method").unwrap();
    assert_eq!(r.node(i).papers.len(), 2);
    assert_eq!(r.uses(&b)[0].node, "m:boundary element method");
}

#[test]
fn a_papers_sentence_joins_two_names() {
    let mut r = Registry::new();
    let p = profile_of(
        1,
        "The proper orthogonal decomposition, also known as the Karhunen–Loève expansion, gives optimal modes.",
        &r.known(),
    );
    for m in &p.mentions {
        r.add_mention(p.paper, m);
    }
    r.learn_from(&p);
    assert_eq!(
        r.find("proper orthogonal decomposition"),
        r.find("Karhunen-Loeve expansion")
    );
    let rel = r.name_relations(20);
    assert!(
        rel.iter().any(|(a, b, rel, _)| {
            let ab = format!("{a}|{b}");
            ab.contains("orthogonal") && ab.contains("Karhunen") && *rel == Relation::Equivalent
        }),
        "{rel:?}"
    );
}

#[test]
fn a_papers_sentence_states_a_special_case() {
    let mut r = Registry::new();
    r.add_pack(
        "core",
        &[
            page("Kalman filter", 1, &[]),
            page("Bayes filter", 2, &["Bayesian filtering"]),
        ],
    );
    let p = profile_of(
        3,
        "The Kalman filter is a special case of Bayesian filtering for linear Gaussian models.",
        &r.known(),
    );
    r.learn_from(&p);
    let (k, b) = (
        r.find("kalman filter").unwrap(),
        r.find("bayes filter").unwrap(),
    );
    let (rel, st) = r.between(k, b).unwrap();
    assert_eq!(rel, Relation::SpecialCaseOf);
    assert!(st.unwrap().quote.starts_with("The Kalman filter is"));
}

#[test]
fn two_pack_pages_said_to_be_one_stay_two_and_are_related() {
    let mut r = Registry::new();
    r.add_pack(
        "core",
        &[
            page("Principal component analysis", 1, &[]),
            page("Proper orthogonal decomposition", 2, &[]),
        ],
    );
    let p = profile_of(
        4,
        "Principal component analysis is equivalent to the proper orthogonal decomposition.",
        &r.known(),
    );
    r.learn_from(&p);
    let (a, b) = (
        r.find("principal component analysis").unwrap(),
        r.find("proper orthogonal decomposition").unwrap(),
    );
    assert_ne!(a, b);
    assert_eq!(r.between(a, b).unwrap().0, Relation::Equivalent);
    let _ = mentions;
}

#[test]
fn built_in_names_join_one_method_and_relate_its_special_cases() {
    let mut r = Registry::new();
    r.add_seed();
    let pod = r.find("proper orthogonal decomposition").unwrap();
    assert_eq!(r.find("principal component analysis"), Some(pod));
    assert_eq!(r.find("Karhunen-Loeve decomposition"), Some(pod));
    assert_eq!(r.find("kriging"), r.find("Gaussian process regression"));
    assert!(r.find("kriging").is_some());
    // Related, not joined.
    let fem = r.find("finite element method").unwrap();
    let galerkin = r.find("Galerkin method").unwrap();
    assert_ne!(fem, galerkin);
    assert!(r.between(fem, galerkin).is_some());
}

#[test]
fn built_in_names_do_not_join_two_pack_pages() {
    let mut r = Registry::new();
    r.add_pack(
        "core",
        &[
            page("Principal component analysis", 1, &[]),
            page("Proper orthogonal decomposition", 2, &[]),
        ],
    );
    r.add_seed();
    let (a, b) = (
        r.find("principal component analysis").unwrap(),
        r.find("proper orthogonal decomposition").unwrap(),
    );
    assert_ne!(a, b);
    assert_eq!(r.between(a, b).map(|s| s.0), Some(Relation::Equivalent));
}
