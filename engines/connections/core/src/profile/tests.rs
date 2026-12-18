#![allow(clippy::unwrap_used)]

use ep_connections_contract::profile::{
    EquationFrom, PaperText, ParagraphRole, TextMarker, TextParagraph, TextReference,
};

use super::*;
use crate::signature::{How, compare, sign};

fn para(n: u32, role: ParagraphRole, section: &str, page: u32, text: &str) -> TextParagraph {
    TextParagraph {
        n,
        role,
        section: section.into(),
        pages: [page, page],
        text: text.into(),
    }
}

fn text(paragraphs: Vec<TextParagraph>) -> PaperText {
    PaperText {
        paper: paper(1),
        title: Some("Boundary elements for the Dirichlet problem on a disk".into()),
        doi: Some("https://doi.org/10.1000/ABC.1".into()),
        paragraphs,
        formulas: vec![],
        markers: vec![],
        references: vec![],
    }
}

#[test]
fn sentences_do_not_end_at_abbreviations() {
    let t = "We follow Smith et al. [3] here. See Eq. (4) and Fig. 2 for details. The end.";
    let s: Vec<&str> = sentences(t).iter().map(|(a, b)| &t[*a..*b]).collect();
    assert_eq!(
        s,
        [
            "We follow Smith et al. [3] here.",
            "See Eq. (4) and Fig. 2 for details.",
            "The end."
        ]
    );
}

#[test]
fn method_names_are_found_by_their_shape_with_their_abbreviation() {
    let t = text(vec![
        para(
            0,
            ParagraphRole::Method,
            "2 Method",
            3,
            "We use the proper orthogonal decomposition (POD) of the wake. A novel numerical method is not a name. POD modes are sorted by energy.",
        ),
        para(
            1,
            ParagraphRole::Introduction,
            "1 Introduction",
            1,
            "Earlier work applied the boundary element method to such flows. The boundary element method needs the boundary only.",
        ),
    ]);
    let m = mentions(&t, &KnownNames::default());
    let pod = m
        .iter()
        .find(|m| m.key == "proper orthogonal decomposition")
        .unwrap();
    assert_eq!(pod.short.as_deref(), Some("POD"));
    assert_eq!(
        pod.count, 2,
        "the abbreviation later counts as the same method"
    );
    assert_eq!(pod.role, ParagraphRole::Method);
    assert_eq!(pod.page, 3);
    assert_eq!(
        pod.quote,
        "We use the proper orthogonal decomposition (POD) of the wake."
    );
    assert!(m.iter().any(|m| m.key == "boundary element method"));
    assert!(
        m.iter().all(|m| !m.key.contains("numerical method")),
        "generic words make no name: {m:?}"
    );
}

#[test]
fn a_shape_named_once_is_no_mention_and_soft_hyphens_join_words() {
    let t = text(vec![para(
        0,
        ParagraphRole::Method,
        "Method",
        1,
        "Several solution techniques exist. The finite dif\u{ad}ference method is used. The finite dif\u{ad}ference method converges.",
    )]);
    let keys: Vec<String> = mentions(&t, &KnownNames::default())
        .into_iter()
        .map(|m| m.key)
        .collect();
    assert_eq!(keys, ["finite difference method"]);
}

#[test]
fn known_names_are_found_whatever_their_spelling() {
    let known = KnownNames::new(["Kriging", "Gaussian process regression", "Kalman filter"]);
    let t = text(vec![para(
        0,
        ParagraphRole::Method,
        "Method",
        2,
        "The field is interpolated by kriging, and a Kalman-filter tracks the state.",
    )]);
    let m = mentions(&t, &known);
    let keys: Vec<&str> = m.iter().map(|m| m.key.as_str()).collect();
    assert!(keys.contains(&"kriging"), "{keys:?}");
    assert!(keys.contains(&"kalman filter"), "{keys:?}");
}

#[test]
fn a_mention_carries_the_citations_of_its_sentence() {
    let mut t = text(vec![para(
        0,
        ParagraphRole::Method,
        "Method",
        4,
        "The boundary element method [12] reduces the problem to the boundary. Nothing cited here for the boundary element method.",
    )]);
    t.markers = vec![
        TextMarker {
            page: 4,
            text: "[12]".into(),
            entries: vec![11],
        },
        TextMarker {
            page: 9,
            text: "[12]".into(),
            entries: vec![99],
        },
    ];
    let m = mentions(&t, &KnownNames::default());
    let bem = m
        .iter()
        .find(|m| m.key == "boundary element method")
        .unwrap();
    assert_eq!(bem.cites, vec![11], "only markers of the same page count");
}

#[test]
fn named_equations_sign_and_steady_heat_meets_laplace() {
    let t = text(vec![
        para(
            0,
            ParagraphRole::Method,
            "Method",
            1,
            "We solve Laplace's equation on the unit disk.",
        ),
        para(
            1,
            ParagraphRole::Method,
            "Model",
            2,
            "Temperature obeys the heat equation in the plate.",
        ),
    ]);
    let eq = equations(&t, &[]);
    assert_eq!(eq.len(), 2, "{eq:?}");
    assert!(eq.iter().all(|e| e.from == EquationFrom::Named));
    let lap = eq.iter().find(|e| e.family == "laplace").unwrap();
    let heat = eq.iter().find(|e| e.family == "diffusion").unwrap();
    assert_eq!(lap.quote, "We solve Laplace's equation on the unit disk.");
    let m = compare(&sign(&heat.latex).unwrap(), &sign(&lap.latex).unwrap()).unwrap();
    assert!(matches!(m.how, How::Reduced { .. }), "{m:?}");
}

#[test]
fn every_named_form_signs_to_its_family() {
    for (name, latex) in named_forms() {
        let s = sign(latex).unwrap_or_else(|e| panic!("{name}: {latex}: {e}"));
        assert_ne!(s.family, Family::Unknown, "{name}: {}", s.normal);
    }
}

#[test]
fn lines_of_text_that_read_as_equations_are_signed() {
    let t = text(vec![]);
    let lines = vec![
        (3, "−∆u = g in Ω".to_owned()),
        (3, "where g is the heat source".to_owned()),
        (4, "x = 2".to_owned()),
    ];
    let eq = equations(&t, &lines);
    assert_eq!(eq.len(), 1, "{eq:?}");
    assert_eq!(eq[0].from, EquationFrom::Text);
    assert_eq!(eq[0].family, "poisson");
}

#[test]
fn references_become_source_keys() {
    let mut t = text(vec![]);
    t.references = vec![
        TextReference {
            index: 0,
            text: "A".into(),
            doi: Some("10.1016/J.JCP.2020.1".into()),
            ..TextReference::default()
        },
        TextReference {
            index: 1,
            text: "B".into(),
            arxiv: Some("2112.12067v1".into()),
            ..TextReference::default()
        },
        TextReference {
            index: 2,
            text: "C".into(),
            title: Some("A tutorial on principal component analysis".into()),
            ..TextReference::default()
        },
        TextReference {
            index: 3,
            text: "D".into(),
            title: Some("Notes".into()),
            ..TextReference::default()
        },
    ];
    let k: Vec<String> = sources(&t).into_iter().map(|s| s.key).collect();
    assert_eq!(
        k,
        [
            "arxiv:2112.12067",
            "doi:10.1016/j.jcp.2020.1",
            "title:tutorial principal component analysis"
        ]
    );
    let p = profile(&t, &[], &KnownNames::default(), 5);
    assert_eq!(p.own_keys[0], "doi:10.1000/abc.1");
    assert_eq!(p.made_ms, 5);
}

#[test]
fn terms_count_words_and_pairs_without_stop_words() {
    let t = text(vec![para(
        0,
        ParagraphRole::Method,
        "Method",
        1,
        "The boundary integral is evaluated. The boundary integral is singular at the node.",
    )]);
    let terms = terms(&t);
    assert!(
        terms.contains(&("boundary integral".to_owned(), 2)),
        "{terms:?}"
    );
    assert!(terms.iter().all(|(w, _)| w != "the"));
}

#[test]
fn section_roles_come_from_knowledge_and_headings() {
    assert_eq!(role_of("method", "2 Method", 4), ParagraphRole::Method);
    assert_eq!(
        role_of("other", "3 Governing equations", 9),
        ParagraphRole::Method
    );
    assert_eq!(role_of("other", "Abstract", 0), ParagraphRole::Abstract);
    assert_eq!(
        role_of("other", "Related work", 3),
        ParagraphRole::Background
    );
}

#[test]
fn the_longest_equation_name_wins_and_plurals_read_as_one() {
    let n = named_in("The incompressible Navier-Stokes equations are solved.");
    assert_eq!(n.len(), 1, "{n:?}");
    assert!(n[0].0.contains("navier"), "{n:?}");
    assert_eq!(
        named_in("A reaction diffusion equation models the front."),
        Vec::new()
    );
}

#[test]
fn one_equation_named_by_two_fields_has_one_form() {
    let form = |s: &str| named_in(s).first().map(|x| x.1);
    assert!(form("Darcy flow in the aquifer.").is_some());
    assert_eq!(
        form("We solve the screened Poisson equation."),
        form("The Debye-Huckel equation gives the potential.")
    );
    assert_eq!(
        form("Fick's second law describes the species."),
        form("The heat equation describes the temperature.")
    );
}

#[test]
fn equation_families_and_surnames_are_shown_as_a_reader_writes_them() {
    assert_eq!(equation_title("poisson"), "Poisson's equation");
    assert_eq!(equation_title("navier_stokes"), "Navier–Stokes equations");
    assert!(shown_name("navier-stokes equations").starts_with("Navier"));
}
