#![allow(clippy::unwrap_used)]

use ep_connections_contract::pack::PackPage;
use ep_connections_contract::profile::{
    PaperText, ParagraphRole, Profile, TextParagraph, TextReference,
};
use ep_connections_contract::{EdgeKind, Relation};

use super::*;
use crate::profile::{self, KnownNames, paper};
use crate::registry::Registry;

fn prof(n: u128, paras: &[(ParagraphRole, &str)], refs: &[&str], reg: &Registry) -> Profile {
    let t = PaperText {
        paper: paper(n),
        title: Some(format!("Paper number {n} about things")),
        doi: None,
        paragraphs: paras
            .iter()
            .enumerate()
            .map(|(i, (role, text))| TextParagraph {
                n: u32::try_from(i).unwrap(),
                role: *role,
                section: "S".into(),
                pages: [1, 1],
                text: (*text).into(),
            })
            .collect(),
        formulas: vec![],
        markers: vec![],
        references: refs
            .iter()
            .enumerate()
            .map(|(i, d)| TextReference {
                index: u32::try_from(i).unwrap(),
                text: String::new(),
                doi: Some((*d).into()),
                ..TextReference::default()
            })
            .collect(),
    };
    profile::profile(&t, &[], &reg.known(), 0)
}

fn page(title: &str, id: u64) -> PackPage {
    PackPage {
        title: title.into(),
        page_id: id,
        revision: 1,
        url: String::new(),
        wikidata: None,
        sections: vec![],
        redirects: vec![],
        aliases: vec![],
        reason: String::new(),
    }
}

fn library(reg: &mut Registry) -> Vec<Profile> {
    let m = ParagraphRole::Method;
    let ps = vec![
        prof(
            1,
            &[(
                m,
                "We solve Laplace's equation with the boundary element method. The boundary element method needs the boundary only. Laplace's equation has a known fundamental solution. The boundary element method is fast. For Laplace's equation the kernel is a logarithm.",
            )],
            &[],
            reg,
        ),
        prof(
            2,
            &[(
                m,
                "Steady temperature fields follow the heat equation in the steady state. The heat equation is discretised. Mesh refinement of the heat equation is studied.",
            )],
            &[],
            reg,
        ),
        prof(
            3,
            &[(
                m,
                "We apply the proper orthogonal decomposition to the wake. The proper orthogonal decomposition gives modes.",
            )],
            &[],
            reg,
        ),
        prof(
            4,
            &[(
                m,
                "A tutorial on principal component analysis. Principal component analysis reduces dimension.",
            )],
            &[],
            reg,
        ),
        prof(
            5,
            &[(m, "Graph colouring of planar maps with four colours.")],
            &["10.1/x", "10.1/y"],
            reg,
        ),
        prof(
            6,
            &[(m, "Colour classes of planar graphs again.")],
            &["10.1/x", "10.1/y", "10.1/z"],
            reg,
        ),
    ];
    for p in &ps {
        for mm in &p.mentions {
            reg.add_mention(p.paper, mm);
        }
    }
    ps
}

#[test]
fn bem_for_laplace_meets_steady_heat_conduction_by_its_equation() {
    let mut reg = Registry::new();
    let ps = library(&mut reg);
    let e = edges(&ps, &reg);
    let bem_heat = e
        .iter()
        .find(|e| e.id == edge_id(paper(1), paper(2)))
        .unwrap();
    assert!(
        matches!(
            bem_heat.kind,
            EdgeKind::SameEquation | EdgeKind::MethodAppliedToProblem
        ),
        "{bem_heat:?}"
    );
    assert!(
        bem_heat
            .evidence
            .iter()
            .any(|q| q.quote.contains("Laplace's equation"))
    );
    assert!(
        bem_heat
            .evidence
            .iter()
            .any(|q| q.quote.contains("heat equation"))
    );
}

#[test]
fn pca_and_pod_are_the_same_method_by_other_names_once_the_registry_relates_them() {
    let mut reg = Registry::new();
    reg.add_pack(
        "core",
        &[
            page("Principal component analysis", 1),
            page("Proper orthogonal decomposition", 2),
        ],
    );
    reg.add_pack_relation(
        "Proper orthogonal decomposition",
        "Principal component analysis",
        Relation::Equivalent,
        "POD is equivalent to principal component analysis.",
    );
    let ps = library(&mut reg);
    let e = edges(&ps, &reg);
    let pod_pca = e
        .iter()
        .find(|e| e.id == edge_id(paper(3), paper(4)))
        .unwrap();
    assert_eq!(pod_pca.kind, EdgeKind::SameMethodOtherNames, "{pod_pca:?}");
    assert!(
        pod_pca
            .evidence
            .iter()
            .any(|q| q.quote.starts_with("POD is equivalent"))
    );
}

#[test]
fn without_the_relation_pca_and_pod_do_not_connect() {
    let mut reg = Registry::new();
    let ps = library(&mut reg);
    let e = edges(&ps, &reg);
    assert!(
        e.iter().all(|e| e.id != edge_id(paper(3), paper(4))),
        "{e:?}"
    );
}

#[test]
fn shared_references_give_a_shared_source_edge_and_unrelated_papers_none() {
    let mut reg = Registry::new();
    let ps = library(&mut reg);
    let e = edges(&ps, &reg);
    let s = e
        .iter()
        .find(|e| e.id == edge_id(paper(5), paper(6)))
        .unwrap();
    assert_eq!(s.kind, EdgeKind::SharedSource);
    assert!(e.iter().all(|e| e.id != edge_id(paper(1), paper(5))));
}

#[test]
fn meaning_alone_gives_at_most_related() {
    let mut reg = Registry::new();
    let mut ps = library(&mut reg);
    // Unit vectors: papers 5 and 6 close, the others spread.
    let dims = 8;
    for (i, p) in ps.iter_mut().enumerate() {
        let mut v = vec![0.0f32; dims];
        v[i] = 1.0;
        if i == 5 {
            v = vec![0.0; dims];
            v[4] = 0.995;
            v[5] = 0.0999;
        }
        p.vectors = vec![v];
        p.embedder = Some("e".into());
        p.sources.clear();
    }
    let e = edges(&ps, &reg);
    let r = e
        .iter()
        .find(|e| e.id == edge_id(paper(5), paper(6)))
        .unwrap();
    assert_eq!(r.kind, EdgeKind::Related);
    assert!(r.confidence <= 0.5);
    let _ = KnownNames::default();
}

#[test]
fn an_equation_named_once_in_passing_connects_nothing() {
    let mut reg = Registry::new();
    let m = ParagraphRole::Method;
    let ps = vec![
        prof(
            1,
            &[(
                m,
                "We solve Laplace's equation with boundary elements. Laplace's equation has a known kernel. Laplace's equation is linear.",
            )],
            &[],
            &reg,
        ),
        prof(
            2,
            &[(
                ParagraphRole::Introduction,
                "Benchmarks include the heat equation, the wave equation, Poisson's equation and Helmholtz equation.",
            )],
            &[],
            &reg,
        ),
    ];
    for p in &ps {
        for mm in &p.mentions {
            reg.add_mention(p.paper, mm);
        }
    }
    let e = edges(&ps, &reg);
    assert!(e.is_empty(), "{e:?}");
}

#[test]
fn edges_come_strongest_first_with_stable_ids() {
    let mut reg = Registry::new();
    let ps = library(&mut reg);
    let e = edges(&ps, &reg);
    assert!(e.windows(2).all(|w| w[0].confidence >= w[1].confidence));
    assert_eq!(edge_id(paper(2), paper(1)), edge_id(paper(1), paper(2)));
}

#[test]
fn a_common_method_that_is_each_papers_own_still_joins_them() {
    let mut reg = Registry::new();
    let m = ParagraphRole::Other;
    let pinn = "Physics-informed neural networks (PINNs) solve the flow.";
    let mut ps: Vec<Profile> = (1..=6)
        .map(|i| {
            prof(
                i,
                &[
                    (m, pinn),
                    (m, "Other work used physics-informed neural networks too."),
                ],
                &[],
                &reg,
            )
        })
        .collect();
    ps[0].title = Some("Hybrid physics-informed neural networks for flow".into());
    ps[1].title = Some("Constrained physics-informed neural networks for waves".into());
    for p in &ps {
        for mm in &p.mentions {
            reg.add_mention(p.paper, mm);
        }
    }
    let e = edges(&ps, &reg);
    let first = e.iter().find(|x| {
        (x.a == ps[0].paper && x.b == ps[1].paper) || (x.a == ps[1].paper && x.b == ps[0].paper)
    });
    assert!(
        first.is_some_and(|x| x.kind == EdgeKind::SameMethod),
        "{e:?}"
    );
    assert!(
        !e.iter().any(|x| x.a == ps[2].paper && x.b == ps[3].paper
            || x.a == ps[3].paper && x.b == ps[2].paper),
        "named in passing in every paper, it joins none"
    );
}

#[test]
fn one_shared_topic_word_is_not_a_shared_method() {
    let mut reg = Registry::new();
    reg.add_pack(
        "core",
        &[ep_connections_contract::pack::PackPage {
            title: "Combustion".into(),
            page_id: 7,
            revision: 1,
            url: String::new(),
            wikidata: None,
            sections: vec![],
            redirects: vec![],
            aliases: vec![],
            reason: String::new(),
        }],
    );
    let m = ParagraphRole::Method;
    let ps = vec![
        prof(
            1,
            &[(
                m,
                "We model combustion of propane. Combustion is fast. Combustion heats the gas.",
            )],
            &[],
            &reg,
        ),
        prof(
            2,
            &[(
                m,
                "Biomass combustion emits carbon. Combustion in power plants is slow. Combustion is studied.",
            )],
            &[],
            &reg,
        ),
        prof(3, &[(m, "Nothing in common here at all.")], &[], &reg),
    ];
    for p in &ps {
        for mm in &p.mentions {
            reg.add_mention(p.paper, mm);
        }
    }
    let e = edges(&ps, &reg);
    assert!(e.iter().all(|x| x.kind != EdgeKind::SameMethod), "{e:?}");
}

fn seeded(texts: &[(u128, &str)]) -> (Registry, Vec<Profile>) {
    let mut reg = Registry::new();
    reg.add_seed();
    // Papers on other things, so that what the two share is not what every paper has.
    let others = [
        (91, "Graph colouring of planar maps with four colours."),
        (92, "A survey of medieval trade routes across the Alps."),
        (93, "Protein folding pathways studied by mass spectrometry."),
        (
            94,
            "Voting behaviour in municipal elections of small towns.",
        ),
    ];
    let ps: Vec<Profile> = texts
        .iter()
        .chain(others.iter())
        .map(|(n, t)| prof(*n, &[(ParagraphRole::Method, t)], &[], &reg))
        .collect();
    for p in &ps {
        for mm in &p.mentions {
            reg.add_mention(p.paper, mm);
        }
    }
    (reg, ps)
}

#[test]
fn one_method_under_two_names_links_with_no_pack_and_says_each_papers_name() {
    let (reg, ps) = seeded(&[
        (
            1,
            "We apply the proper orthogonal decomposition to the wake. The proper orthogonal decomposition gives modes. The proper orthogonal decomposition ranks them by energy.",
        ),
        (
            2,
            "A tutorial on principal component analysis. Principal component analysis reduces dimension. Principal component analysis keeps the variance.",
        ),
    ]);
    let e = edges(&ps, &reg);
    let e = e
        .iter()
        .find(|e| e.id == edge_id(paper(1), paper(2)))
        .unwrap();
    assert_eq!(e.kind, EdgeKind::SameMethodOtherNames, "{e:?}");
    let m = e
        .shared
        .iter()
        .find(|s| s.channel == Channel::Method)
        .unwrap();
    let (a, b) = (m.a.clone().unwrap(), m.b.clone().unwrap());
    let both = format!("{a} | {b}").to_lowercase();
    assert!(both.contains("proper orthogonal decomposition"), "{m:?}");
    assert!(both.contains("principal component analysis"), "{m:?}");
}

#[test]
fn one_equation_under_two_fields_names_is_told_with_the_step_between_the_forms() {
    let (reg, ps) = seeded(&[
        (
            1,
            "The electrostatic potential obeys Laplace's equation. Laplace's equation is solved on the disk. The solution of Laplace's equation is smooth.",
        ),
        (
            2,
            "Temperature follows the heat equation. The heat equation is discretised in time. Mesh refinement of the heat equation is studied.",
        ),
    ]);
    let e = edges(&ps, &reg);
    let e = e
        .iter()
        .find(|e| e.id == edge_id(paper(1), paper(2)))
        .unwrap();
    let q = e
        .shared
        .iter()
        .find(|s| s.channel == Channel::Equation)
        .unwrap();
    assert!(!q.name.is_empty(), "{q:?}");
    assert!(
        !q.steps.is_empty(),
        "the heat equation meets Laplace's in the steady state: {q:?}"
    );
    // The other paper's own name of it is kept.
    assert!(
        q.b.as_deref()
            .is_some_and(|b| b.to_lowercase().contains("heat")),
        "{q:?}"
    );
}

#[test]
fn shared_terms_are_phrases_never_single_words_or_plain_talk() {
    let text = "The thermal boundary layer grows along the plate. The thermal boundary layer is thin. \
                The largest value is found near the wall. The largest value falls downstream. \
                We use the finite volume method. The finite volume method is conservative.";
    let (reg, ps) = seeded(&[(1, text), (2, text)]);
    let e = edges(&ps, &reg);
    let e = e
        .iter()
        .find(|e| e.id == edge_id(paper(1), paper(2)))
        .unwrap();
    let words: Vec<&str> = e
        .shared
        .iter()
        .filter(|s| s.channel == Channel::Words)
        .map(|s| s.name.as_str())
        .collect();
    assert!(words.iter().all(|w| w.contains(' ')), "{words:?}");
    assert!(words.iter().all(|w| !w.contains("largest")), "{words:?}");
    assert!(
        e.shared.iter().any(
            |s| s.channel == Channel::Method && s.name.to_lowercase().contains("finite volume")
        ),
        "{:?}",
        e.shared
    );
}
