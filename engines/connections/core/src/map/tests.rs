#![allow(clippy::unwrap_used, clippy::cast_precision_loss)]

use ep_connections_contract::profile::{PaperText, ParagraphRole, Profile, TextParagraph};
use ep_connections_contract::work::MarkKind;

use super::*;
use crate::fuse::edges;
use crate::profile::{self, paper};
use crate::registry::Registry;

/// A paper whose method paragraph is `text`, with a meaning vector near `topic` (an axis).
#[allow(clippy::many_single_char_names)] // short names of a test's parts
fn prof(n: u128, text: &str, topic: usize, wobble: f32, reg: &Registry) -> Profile {
    let t = PaperText {
        paper: paper(n),
        title: Some(format!("Paper number {n}")),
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
    let mut p = profile::profile(&t, &[], &reg.known(), 0);
    let mut v = vec![0.0f32; 8];
    v[topic] = 1.0;
    v[(topic + 1) % 8] = wobble;
    let l = v.iter().map(|x| x * x).sum::<f32>().sqrt();
    p.vectors = vec![v.into_iter().map(|x| x / l).collect()];
    p.embedder = Some("e5".into());
    p
}

fn library() -> (Vec<Profile>, Registry) {
    let mut reg = Registry::new();
    let pinn = "Physics-informed neural networks (PINNs) solve the flow. The PINN loss holds the residual.";
    let lap = "We solve Laplace's equation on the disk. Laplace's equation has a logarithmic kernel. Laplace's equation again.";
    let ps = vec![
        prof(1, pinn, 0, 0.1, &reg),
        prof(2, pinn, 0, 0.2, &reg),
        prof(3, pinn, 0, 0.15, &reg),
        prof(4, lap, 4, 0.1, &reg),
        prof(5, lap, 4, 0.2, &reg),
        prof(
            6,
            "Nothing shared here at all, only words of its own.",
            6,
            0.0,
            &reg,
        ),
    ];
    for p in &ps {
        for m in &p.mentions {
            reg.add_mention(p.paper, m);
        }
    }
    (ps, reg)
}

fn dist(a: [f32; 3], b: [f32; 3]) -> f32 {
    a.iter()
        .zip(&b)
        .map(|(x, y)| (x - y) * (x - y))
        .sum::<f32>()
        .sqrt()
}

#[test]
fn the_same_papers_give_the_same_map_inside_the_unit_ball() {
    let (ps, reg) = library();
    let e = edges(&ps, &reg);
    let one = library_map(&ps, &ps, &reg, &e);
    let two = library_map(&ps, &ps, &reg, &e);
    assert_eq!(one, two);
    assert_eq!(one.papers.len(), 6);
    for p in &one.papers {
        assert!(dist(p.at, [0.0; 3]) <= 0.901, "{p:?}");
        assert!(p.placed_by_meaning);
    }
}

#[test]
fn papers_of_one_topic_sit_nearer_than_papers_of_two() {
    let (ps, reg) = library();
    let m = library_map(&ps, &ps, &reg, &edges(&ps, &reg));
    let at = |i: usize| m.papers[i].at;
    let same = dist(at(0), at(1))
        .max(dist(at(1), at(2)))
        .max(dist(at(3), at(4)));
    let other = dist(at(0), at(3))
        .min(dist(at(2), at(4)))
        .min(dist(at(0), at(5)));
    assert!(same < other, "{same} vs {other}: {:?}", m.papers);
}

#[test]
fn a_field_needs_two_papers_and_is_named_by_what_they_share() {
    let (ps, reg) = library();
    let m = library_map(&ps, &ps, &reg, &edges(&ps, &reg));
    assert!(
        m.fields.iter().all(|f| f.papers.len() >= 2),
        "{:?}",
        m.fields
    );
    let pinn = m.fields.iter().find(|f| f.papers.contains(&0)).unwrap();
    assert_eq!(pinn.papers, vec![0, 1, 2]);
    assert_eq!(pinn.named_by, "method");
    assert!(
        pinn.name.to_lowercase().contains("physics"),
        "{}",
        pinn.name
    );
    let lap = m.fields.iter().find(|f| f.papers.contains(&3)).unwrap();
    assert_eq!(lap.named_by, "equation");
    assert!(lap.name.starts_with("Laplace"), "{}", lap.name);
    assert!(m.papers[5].field.is_none(), "a paper alone joins no cloud");
}

#[test]
fn shared_methods_and_equations_are_marks_with_every_use() {
    let (ps, reg) = library();
    let m = library_map(&ps, &ps, &reg, &edges(&ps, &reg));
    let method = m.marks.iter().find(|k| k.kind == MarkKind::Method).unwrap();
    assert_eq!(
        method.uses.iter().map(|u| u.paper).collect::<Vec<_>>(),
        vec![0, 1, 2]
    );
    assert!(method.uses[0].quote.contains("Physics-informed"));
    let eq = m
        .marks
        .iter()
        .find(|k| k.kind == MarkKind::Equation)
        .unwrap();
    assert_eq!(eq.uses.len(), 2);
    assert!(m.marks.len() <= MAX_MARKS);
}

#[test]
fn only_the_papers_asked_and_the_edges_between_them() {
    let (ps, reg) = library();
    let all = edges(&ps, &reg);
    assert!(all.iter().any(|e| e.a == ps[3].paper || e.b == ps[3].paper));
    let some = &ps[..3];
    let m = library_map(some, &ps, &reg, &all);
    assert_eq!(m.papers.len(), 3);
    assert_ne!(m.edges.len(), 0);
    assert!(
        m.edges
            .iter()
            .all(|e| some.iter().any(|p| p.paper == e.a) && some.iter().any(|p| p.paper == e.b))
    );
}

/// A paper with a title, an abstract and a method paragraph, its meaning the same as every
/// other's: only its words can tell it apart.
fn written(n: u128, title: &str, abstract_text: &str, method: &str, reg: &Registry) -> Profile {
    let para = |k: u32, role, text: &str| TextParagraph {
        n: k,
        role,
        section: String::new(),
        pages: [1, 1],
        text: text.into(),
    };
    let t = PaperText {
        paper: paper(n),
        title: Some(title.into()),
        doi: None,
        paragraphs: vec![
            para(0, ParagraphRole::Abstract, abstract_text),
            para(1, ParagraphRole::Method, method),
        ],
        formulas: vec![],
        markers: vec![],
        references: vec![],
    };
    let mut p = profile::profile(&t, &[], &reg.known(), 0);
    p.vectors = vec![vec![1.0, 0.0, 0.0, 0.0]];
    p.embedder = Some("e5".into());
    p
}

fn add_mentions(ps: &[Profile], reg: &mut Registry) {
    for p in ps {
        for m in &p.mentions {
            reg.add_mention(p.paper, m);
        }
    }
}

/// Three papers on finite elements, three on language models, one on neither; all train
/// something, and their meaning is the same.
fn topics() -> (Vec<Profile>, Registry) {
    let mut reg = Registry::new();
    let train = "The training process takes an hour. The training process is stopped early. \
                 We repeat the training process.";
    let fem = [
        "A priori error bounds for the finite element method",
        "Finite element approximation of an obstacle problem",
        "Adaptive finite element methods on curved meshes",
    ];
    let llm = [
        "Large language models as annotators of survey answers",
        "Prompting large language models for code review",
        "Large language models forget what they read",
    ];
    let mut ps = Vec::new();
    for (k, t) in fem.iter().enumerate() {
        ps.push(written(
            k as u128 + 1,
            t,
            "We study the finite element method for elliptic problems on a mesh. The finite \
             element method converges with the mesh size.",
            train,
            &reg,
        ));
    }
    for (k, t) in llm.iter().enumerate() {
        ps.push(written(
            k as u128 + 4,
            t,
            "Large language models answer questions from a prompt. We ask large language \
             models about text written by people.",
            train,
            &reg,
        ));
    }
    ps.push(written(
        7,
        "Bird song in the city at dawn",
        "Birds sing earlier where streets are loud.",
        train,
        &reg,
    ));
    add_mentions(&ps, &mut reg);
    (ps, reg)
}

#[test]
fn papers_are_grouped_by_what_their_titles_and_openings_say() {
    let (ps, reg) = topics();
    let m = library_map(&ps, &ps, &reg, &edges(&ps, &reg));
    let groups: Vec<Vec<usize>> = m.fields.iter().map(|f| f.papers.clone()).collect();
    assert_eq!(groups, vec![vec![0, 1, 2], vec![3, 4, 5]], "{:?}", m.fields);
    assert!(m.papers[6].field.is_none());
    let at = |i: usize| m.papers[i].at;
    assert!(dist(at(0), at(1)) < dist(at(0), at(3)), "{:?}", m.papers);
}

#[test]
fn a_field_is_named_by_what_its_papers_present_never_by_a_generic_method() {
    let (ps, reg) = topics();
    let m = library_map(&ps, &ps, &reg, &edges(&ps, &reg));
    let names: Vec<&str> = m.fields.iter().map(|f| f.name.as_str()).collect();
    assert!(
        names[0].to_lowercase().contains("finite element"),
        "{names:?}"
    );
    assert!(
        names[1].to_lowercase().contains("language model"),
        "{names:?}"
    );
    assert!(
        m.marks
            .iter()
            .all(|k| !k.name.to_lowercase().contains("training")),
        "{:?}",
        m.marks.iter().map(|k| &k.name).collect::<Vec<_>>()
    );
}

#[test]
fn a_method_written_two_ways_is_one_mark() {
    let mut reg = Registry::new();
    let once = |n: u128, name: &str, reg: &Registry| {
        written(
            n,
            &format!("Paper number {n}"),
            "Nothing of note.",
            &format!("{name} (PINNs) solve the flow. The PINN loss holds the residual."),
            reg,
        )
    };
    let ps = vec![
        once(1, "Physics-Informed Neural Networks", &reg),
        once(2, "Physics\u{ad}Informed Neural Networks", &reg),
        once(3, "Physics-Informed Neural Networks", &reg),
    ];
    add_mentions(&ps, &mut reg);
    let m = library_map(&ps, &ps, &reg, &edges(&ps, &reg));
    let pinn: Vec<_> = m
        .marks
        .iter()
        .filter(|k| k.name.to_lowercase().contains("neural"))
        .collect();
    assert_eq!(pinn.len(), 1, "{:?}", m.marks);
    assert_eq!(pinn[0].uses.len(), 3);
}

#[test]
fn a_paper_far_from_the_rest_does_not_shrink_them_into_a_knot() {
    // Eight papers close together, and one far from them all.
    let n = 9;
    let d: Vec<Vec<f64>> = (0..n)
        .map(|i| {
            (0..n)
                .map(|j| match (i, j) {
                    _ if i == j => 0.0,
                    (8, _) | (_, 8) => 1.0,
                    _ => 0.1 + 0.02 * f64::from(u8::try_from((i + j) % 3).unwrap()),
                })
                .collect()
        })
        .collect();
    let at = place(&d, &HashMap::new());
    assert!(at.iter().all(|p| len(*p) <= 0.9 + 1e-9), "{at:?}");
    let spread = (0..8)
        .flat_map(|i| (i + 1..8).map(move |j| (i, j)))
        .map(|(i, j)| len(sub(at[i], at[j])))
        .fold(0.0f64, f64::max);
    assert!(spread > 0.5, "the eight sit in a knot: {spread}, {at:?}");
}

#[test]
fn the_flat_map_keeps_each_field_together_and_apart_from_the_others() {
    // Six topics of three papers: four around a square, and two that differ from each other
    // only along a third axis. Seen from one side, those two lie on each other.
    let centres: [[f64; 3]; 6] = [
        [1.0, 0.0, 0.0],
        [-1.0, 0.0, 0.0],
        [0.0, 1.0, 0.0],
        [0.0, -1.0, 0.0],
        [0.0, 0.0, 0.6],
        [0.0, 0.0, -0.6],
    ];
    let offsets: [[f64; 3]; 3] = [[0.05, 0.0, 0.0], [0.0, 0.05, 0.0], [0.0, 0.0, 0.05]];
    let n = 18;
    let group = |i: usize| i / 3;
    let spot = |i: usize| {
        let (c, o) = (centres[group(i)], offsets[i % 3]);
        [c[0] + o[0], c[1] + o[1], c[2] + o[2]]
    };
    let d: Vec<Vec<f64>> = (0..n)
        .map(|i| (0..n).map(|j| len(sub(spot(i), spot(j)))).collect())
        .collect();
    let fields: Vec<Option<usize>> = (0..n).map(|i| Some(group(i))).collect();
    let apart = |at: &[[f64; 2]]| {
        let centre = |g: usize| {
            let ps: Vec<[f64; 2]> = (0..n).filter(|&i| group(i) == g).map(|i| at[i]).collect();
            [
                ps.iter().map(|p| p[0]).sum::<f64>() / 3.0,
                ps.iter().map(|p| p[1]).sum::<f64>() / 3.0,
            ]
        };
        (0..n).all(|i| {
            let to = |g: usize| (at[i][0] - centre(g)[0]).hypot(at[i][1] - centre(g)[1]);
            (0..6)
                .filter(|&g| g != group(i))
                .all(|g| to(group(i)) * 2.0 < to(g))
        })
    };
    let at = place_flat(&d, &fields);
    assert_eq!(at, place_flat(&d, &fields), "the same papers, the same map");
    assert!(at.iter().all(|p| p[0].hypot(p[1]) <= 0.9 + 1e-9), "{at:?}");
    assert!(apart(&at), "a paper is not with its topic: {at:?}");
    let side: Vec<[f64; 2]> = place(&d, &HashMap::new())
        .iter()
        .map(|p| [p[0], p[1]])
        .collect();
    assert!(
        !apart(&side),
        "the case is too easy: seen from one side, the topics are apart too"
    );
}
