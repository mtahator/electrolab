use super::*;
use ep_connections_contract::PaperId;
use ep_connections_contract::work::{DiscoveredWork, Reached};
use std::collections::HashMap;

fn w(title: &str, v: Option<[f32; 2]>) -> Walked {
    Walked {
        title: title.into(),
        summary: String::new(),
        vector: v.map(|v| {
            let n = (v[0] * v[0] + v[1] * v[1]).sqrt();
            vec![v[0] / n, v[1] / n]
        }),
        venue: String::new(),
    }
}

fn link(from: usize, to: usize) -> CiteLink {
    CiteLink { from, to }
}

fn dist(a: [f32; 3], b: [f32; 3]) -> f32 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

#[test]
fn shared_neighbours_pull_two_works_together() {
    // 1 and 2 are both cited by 0 and both cite 5; 3 and 4 share nothing with them.
    let works: Vec<Walked> = (0..6).map(|i| w(&format!("Work {i}"), None)).collect();
    let links = [
        link(0, 1),
        link(0, 2),
        link(1, 5),
        link(2, 5),
        link(0, 3),
        link(4, 0),
    ];
    let near = neighbours(6, &links);
    let shared = similarity(&works[1], &works[2], &near[1], &near[2]);
    let apart = similarity(&works[3], &works[4], &near[3], &near[4]);
    assert!(shared > apart + 0.05, "{shared} vs {apart}");
    let l = layout(&works, &links, &[]);
    assert!(
        dist(l.at[1], l.at[2]) < dist(l.at[3], l.at[4]),
        "{:?}",
        l.at
    );
}

#[test]
fn close_in_meaning_is_close_in_space() {
    let works = vec![
        w("Start", Some([1.0, 0.0])),
        w("Fluid flow A", Some([0.0, 1.0])),
        w("Fluid flow B", Some([0.05, 1.0])),
        w("Graph theory", Some([1.0, -0.2])),
        w("Graph colouring", Some([1.0, -0.25])),
    ];
    let links = [link(0, 1), link(0, 2), link(0, 3), link(0, 4)];
    let l = layout(&works, &links, &[]);
    assert!(dist(l.at[1], l.at[2]) < dist(l.at[1], l.at[3]));
    assert!(dist(l.at[3], l.at[4]) < dist(l.at[2], l.at[4]));
}

#[test]
fn the_same_walk_gives_the_same_places_inside_the_ball() {
    let works: Vec<Walked> = (0..9)
        .map(|i| {
            w(
                &format!("Work {i}"),
                Some([1.0, f32::from(u8::try_from(i).unwrap()) * 0.3]),
            )
        })
        .collect();
    let links: Vec<CiteLink> = (1..9).map(|i| link(0, i)).collect();
    let a = layout(&works, &links, &[]);
    let b = layout(&works, &links, &[]);
    assert_eq!(a.at, b.at);
    assert!(a.at.iter().all(|p| dist(*p, [0.0; 3]) <= 0.91));
}

#[test]
fn groups_are_named_by_the_words_their_titles_share() {
    let mut works = vec![w("Start", Some([1.0, 1.0]))];
    for t in [
        "Physics-informed neural networks for flow",
        "Neural networks informed by physics",
        "Physics-informed networks for heat transfer",
    ] {
        works.push(w(t, Some([0.0, 1.0])));
    }
    for t in [
        "Boundary element method for acoustics",
        "A fast boundary element method",
        "Boundary element solvers on GPUs",
    ] {
        works.push(w(t, Some([1.0, 0.0])));
    }
    let links: Vec<CiteLink> = (1..7).map(|i| link(0, i)).collect();
    let l = layout(&works, &links, &[]);
    let names: Vec<&str> = l.clusters.iter().map(|c| c.name.as_str()).collect();
    assert!(
        names
            .iter()
            .any(|n| n.contains("Boundary") || n.contains("Element")),
        "{names:?}"
    );
    assert!(
        names
            .iter()
            .any(|n| n.contains("Physic") || n.contains("Network") || n.contains("Informed")),
        "{names:?}"
    );
    for c in &l.clusters {
        assert!(c.works.len() >= 3);
        for &i in &c.works {
            assert_eq!(
                l.cluster[i],
                Some(l.clusters.iter().position(|x| x == c).unwrap())
            );
        }
    }
}

#[test]
fn one_work_has_one_key_whatever_record_it_came_from() {
    assert_eq!(
        work_key(Some("10.1/ABC "), None, Some("W1"), "x"),
        work_key(Some("10.1/abc"), Some("2101.1"), None, "y")
    );
    assert_eq!(
        work_key(None, Some("2101.00001v2"), None, ""),
        work_key(None, Some("2101.00001"), None, "z")
    );
    assert_eq!(
        work_key(None, None, None, "Deep  Learning!"),
        "title:deep learning"
    );
}

#[test]
fn the_most_alike_works_are_kept_and_linked_by_meaning() {
    let mut works = vec![w("Wingtip vortex RANS", Some([1.0, 0.1]))];
    for i in 0..6u8 {
        works.push(w(
            &format!("Tip vortex {i}"),
            Some([1.0, 0.15 + f32::from(i) * 0.01]),
        ));
    }
    for i in 0..6u8 {
        works.push(w(
            &format!("Forest carbon {i}"),
            Some([0.0, 1.0 + f32::from(i) * 0.01]),
        ));
    }
    let links: Vec<CiteLink> = (1..13).map(|i| link(0, i)).collect();
    let a = arrange(&works, &links, 6);
    assert_eq!(a.kept[0], 0, "the paper first");
    assert_eq!(a.kept.len(), 7);
    assert!(
        a.kept[1..].iter().all(|i| (1..7).contains(i)),
        "{:?}",
        a.kept
    );
    assert!(a.to_paper.windows(2).all(|p| p[0] >= p[1]));
    assert!(!a.near.is_empty() && a.near.iter().all(|(x, y, s)| x < y && *s >= LINK_AT));
    assert_eq!(a.layout.at.len(), 7);
    assert!(
        a.links.iter().all(|l| l.from == 0),
        "citations kept in kept indexes"
    );
    // Every kept work is linked to at most its three nearest from its own side.
    let mut from: HashMap<usize, usize> = HashMap::new();
    for (x, _, _) in &a.near {
        *from.entry(*x).or_default() += 1;
    }
    assert!(from.values().all(|c| *c <= NEAREST * 2));
}

#[test]
fn the_kind_of_a_work_comes_from_its_words() {
    assert_eq!(
        work_kind(
            "Large-eddy simulation of a wing tip vortex on overset grids",
            "",
            None
        ),
        WorkKind::Simulation
    );
    assert_eq!(
        work_kind(
            "Turbulence measurements in the near field of a wingtip vortex",
            "We measured the velocity in a wind tunnel.",
            None
        ),
        WorkKind::Experimental
    );
    assert_eq!(
        work_kind(
            "Airplane trailing vortices",
            "A review of what is known.",
            None
        ),
        WorkKind::Review
    );
    assert_eq!(
        work_kind("On the asymptotic theory of vortex cores", "", None),
        WorkKind::Theoretical
    );
    assert_eq!(
        work_kind(
            "Forest carbon from national inventories",
            "Field data and remote sensing.",
            None
        ),
        WorkKind::Field
    );
    assert_eq!(work_kind("A tensorial approach", "", None), WorkKind::Other);
    assert_eq!(
        work_kind("Lessons from the past", "", None),
        WorkKind::Other,
        "an abbreviation is a whole word"
    );
    assert_eq!(
        work_kind(
            "Simulation of wingtip vortex flows with RANS and scale-resolving methods",
            "",
            None
        ),
        WorkKind::Simulation
    );
    // Meaning decides when the words do not.
    assert_eq!(
        work_kind(
            "A tensorial approach",
            "",
            Some(&[0.2, 0.2, 0.2, 0.2, 0.2, 0.6])
        ),
        WorkKind::Data
    );
}

fn ws(title: &str, summary: &str, v: [f32; 2]) -> Walked {
    Walked {
        summary: summary.into(),
        ..w(title, Some(v))
    }
}

#[test]
fn a_group_is_named_by_a_phrase_its_works_share_in_titles_or_abstracts() {
    // The control works' titles share no word; their abstracts share "model predictive control".
    let mut works = vec![w("Start", Some([1.0, 1.0]))];
    for (t, a) in [
        (
            "Heating offices for less",
            "We apply model predictive control to office heating.",
        ),
        (
            "Cooling a campus",
            "A model predictive control scheme cools the campus.",
        ),
        (
            "Smarter thermostats",
            "Thermostats run model predictive control at home.",
        ),
    ] {
        works.push(ws(t, a, [0.0, 1.0]));
    }
    // These share nothing at all.
    for t in ["Granite quarries", "Opera houses", "Tidal pools"] {
        works.push(w(t, Some([1.0, 0.0])));
    }
    let links: Vec<CiteLink> = (1..7).map(|i| link(0, i)).collect();
    let l = layout(&works, &links, &[]);
    let names: Vec<&str> = l.clusters.iter().map(|c| c.name.as_str()).collect();
    assert!(names.contains(&"model predictive control"), "{names:?}");
    // A group whose works share no words is left unnamed, never given a word that says nothing.
    assert!(names.iter().all(|n| *n != "Works"), "{names:?}");
    assert!(names.contains(&""), "{names:?}");
}

#[allow(clippy::default_trait_access)] // the knowledge contract's Work, not named here
fn kept(at: [f32; 3], cluster: Option<usize>, title: &str) -> DiscoveredWork {
    let mut d = DiscoveredWork {
        work: Default::default(),
        level: 1,
        reached: Reached::Reference,
        via: Some(0),
        at,
        flat: [0.0, 0.0],
        cluster,
        in_library: None,
        embedded: true,
        kind: WorkKind::Other,
        similarity: 0.5,
        phrases: Vec::new(),
        expanded: false,
    };
    d.work.title = title.into();
    d
}

#[test]
fn a_walk_kept_before_flat_places_gets_them_with_its_groups_apart() {
    // Two groups apart only in depth: seen from the front they lie on each other.
    let mut works = vec![kept([0.0, 0.0, 0.0], None, "Start")];
    for (k, t) in [
        "Lattice Boltzmann flows",
        "Lattice Boltzmann walls",
        "Lattice Boltzmann jets",
    ]
    .iter()
    .enumerate()
    {
        let k = f32::from(u8::try_from(k).unwrap());
        works.push(kept([0.1 * k, 0.1, 0.8], Some(0), t));
    }
    for (k, t) in [
        "Spectral element cubes",
        "Spectral element shells",
        "Spectral element ducts",
    ]
    .iter()
    .enumerate()
    {
        let k = f32::from(u8::try_from(k).unwrap());
        works.push(kept([0.1 * k, 0.1, -0.8], Some(1), t));
    }
    let cluster = |name: &str, works: Vec<usize>| DiscoverCluster {
        centre: [0.0; 3],
        name: name.into(),
        radius: 0.3,
        works,
    };
    let mut d = Discovery {
        paper: PaperId::from_uuid(uuid::Uuid::from_u128(1)),
        levels: 1,
        per_work: 10,
        works,
        links: Vec::new(),
        near: Vec::new(),
        pool: 7,
        bibliography: 6,
        clusters: vec![
            cluster("Works", vec![1, 2, 3]),
            cluster("Works", vec![4, 5, 6]),
        ],
        made_ms: 0,
        capped: false,
    };
    refresh(&mut d);
    let at = |i: usize| d.works[i].flat;
    let gap = |a: [f32; 2], b: [f32; 2]| ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)).sqrt();
    let within = [(1, 2), (1, 3), (2, 3), (4, 5), (4, 6), (5, 6)]
        .iter()
        .map(|&(a, b)| gap(at(a), at(b)))
        .fold(0.0f32, f32::max);
    let across = (1..4)
        .flat_map(|a| (4..7).map(move |b| (a, b)))
        .map(|(a, b)| gap(at(a), at(b)))
        .fold(f32::INFINITY, f32::min);
    assert!(
        within < across,
        "{within} vs {across}: {:?}",
        d.works.iter().map(|w| w.flat).collect::<Vec<_>>()
    );
    assert!(
        d.works
            .iter()
            .all(|w| w.flat.iter().all(|v| v.abs() <= 0.91))
    );
    // Its groups are named anew from their titles.
    let names: Vec<&str> = d.clusters.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(
        names,
        vec!["Lattice Boltzmann", "Spectral element"],
        "{names:?}"
    );
    // Places already given are kept.
    let before: Vec<[f32; 2]> = d.works.iter().map(|w| w.flat).collect();
    refresh(&mut d);
    assert_eq!(before, d.works.iter().map(|w| w.flat).collect::<Vec<_>>());
}

#[test]
fn a_few_odd_works_do_not_leave_all_the_others_in_one_group() {
    // Two topics of six close works each, and three odd entries far from everything.
    let mut works = vec![w("Start", Some([1.0, 1.0]))];
    for k in 0..6u8 {
        let k = f32::from(k) * 0.02;
        works.push(w("Heat pump control", Some([1.0, 0.3 + k])));
        works.push(w("Neural network surrogates", Some([0.3 + k, 1.0])));
    }
    for t in ["Sirok y", "van den Driessche", "Costa"] {
        works.push(w(t, None));
    }
    let n = works.len();
    let links: Vec<CiteLink> = (1..13).map(|i| link(0, i)).collect();
    let l = layout(&works, &links, &[]);
    let sizes: Vec<usize> = l.clusters.iter().map(|c| c.works.len()).collect();
    assert!(sizes.iter().all(|s| s * 2 <= n), "{sizes:?} of {n}");
    assert!(sizes.iter().filter(|s| **s >= 5).count() >= 2, "{sizes:?}");
}

fn titled(title: &str, summary: &str) -> Walked {
    Walked {
        title: title.into(),
        summary: summary.into(),
        vector: None,
        venue: String::new(),
    }
}

#[test]
fn each_work_is_told_by_the_phrases_it_shares_with_a_few_others() {
    let works = [
        titled("Model predictive control of building heating", ""),
        titled(
            "Economic model predictive control for an office building",
            "",
        ),
        titled(
            "Reinforcement learning for demand response in buildings",
            "",
        ),
        titled(
            "Deep reinforcement learning for building energy control",
            "",
        ),
        titled("Physics-informed neural networks for heat transfer", ""),
        titled(
            "Physics-informed neural networks: a deep learning framework",
            "",
        ),
    ];
    let p = work_phrases(&works);
    assert_eq!(p.len(), works.len());
    // The longest shared phrase, not its parts again.
    assert!(
        p[0].iter()
            .any(|x| x.eq_ignore_ascii_case("model predictive control")),
        "{:?}",
        p[0]
    );
    assert!(
        !p[0]
            .iter()
            .any(|x| x.eq_ignore_ascii_case("predictive control")),
        "{:?}",
        p[0]
    );
    assert!(
        p[2].iter()
            .any(|x| x.eq_ignore_ascii_case("reinforcement learning")),
        "{:?}",
        p[2]
    );
    assert!(
        p[4].iter()
            .any(|x| x.to_lowercase().contains("neural network")),
        "{:?}",
        p[4]
    );
    // A phrase no other work uses is not told.
    assert!(
        !p[4]
            .iter()
            .any(|x| x.to_lowercase().contains("heat transfer")),
        "{:?}",
        p[4]
    );
    assert!(p.iter().all(|x| x.len() <= MOST_PHRASES));
}

#[test]
fn a_link_is_about_the_phrase_both_works_use_and_few_others_do() {
    let works = [
        titled("Model predictive control of building heating", ""),
        titled(
            "Economic model predictive control for an office building",
            "",
        ),
        titled(
            "Reinforcement learning for demand response in buildings",
            "",
        ),
        titled(
            "Deep reinforcement learning for building energy control",
            "",
        ),
        titled("Hamiltonian neural networks", ""),
    ];
    let t = link_topics(&works, &[(0, 1), (2, 3), (0, 4), (1, 1)]);
    assert_eq!(
        t[0].as_ref().map(|t| t.name.to_lowercase()).as_deref(),
        Some("model predictive control")
    );
    assert_eq!(
        t[1].as_ref().map(|t| t.name.to_lowercase()).as_deref(),
        Some("reinforcement learning")
    );
    assert_eq!(t[2], None, "they share nothing");
    assert_eq!(t[3], None, "a work with itself");
}

#[test]
fn phrases_that_run_into_each_other_are_told_as_one() {
    let works = [
        titled(
            "Physics informed neural networks for heat transfer problems",
            "",
        ),
        titled(
            "Physics informed neural networks: a deep learning framework",
            "",
        ),
        titled(
            "Physics informed neural networks for building thermal models",
            "",
        ),
        titled("Model predictive control of a low energy office", ""),
        titled(
            "Real time model predictive control in a low energy house",
            "",
        ),
    ];
    let p = work_phrases(&works);
    // The method's known name stands for the phrase.
    assert!(
        p[0].iter()
            .any(|x| x.eq_ignore_ascii_case("physics-informed neural network")),
        "{:?}",
        p[0]
    );
    assert!(
        !p[0]
            .iter()
            .any(|x| x.eq_ignore_ascii_case("informed neural networks")),
        "{:?}",
        p[0]
    );
    // Short words alone ("low", "real") say nothing.
    assert!(
        !p[3].iter().any(|x| x.eq_ignore_ascii_case("low")),
        "{:?}",
        p[3]
    );
    let t = link_topics(&works, &[(0, 1)]);
    assert_eq!(
        t[0].as_ref().map(|t| t.name.to_lowercase()).as_deref(),
        Some("physics-informed neural network")
    );
    assert_eq!(t[0].as_ref().map(|t| t.kind), Some(TopicKind::Method));
}

#[test]
fn a_link_with_no_phrase_in_common_is_told_by_two_words_both_use() {
    let works = [
        titled("Control of heating in office buildings", ""),
        titled("Buildings under predictive control", ""),
        titled("Hamiltonian neural networks", ""),
        titled("Deep learning", ""),
        titled("Graph theory", ""),
    ];
    let t = link_topics(&works, &[(0, 1)]);
    assert_eq!(
        t[0].as_ref().map(|t| t.name.as_str()),
        Some("buildings · control")
    );
}

fn in_venue(title: &str, summary: &str, venue: &str) -> Walked {
    Walked::of(title, Some(summary), Some(venue), None)
}

#[test]
fn a_journals_name_is_never_what_links_two_works() {
    let works = [
        in_venue(
            "Wall pressure under a turbulent boundary layer",
            "AIAA Journal",
            "AIAA Journal",
        ),
        in_venue(
            "Turbulent boundary layer over a rough plate",
            "Published in the AIAA Journal",
            "AIAA Journal",
        ),
        in_venue("Jet noise at high speed", "AIAA Journal", "AIAA Journal"),
        in_venue("Protein folding pathways", "", "Journal of Fluid Mechanics"),
    ];
    let t = link_topics(&works, &[(0, 1), (0, 2)]);
    for about in t.iter().flatten() {
        let n = about.name.to_lowercase();
        assert!(!n.contains("aiaa") && !n.contains("journal"), "{about:?}");
    }
    for p in work_phrases(&works).iter().flatten() {
        let n = p.to_lowercase();
        assert!(!n.contains("aiaa") && !n.contains("journal"), "{p}");
    }
}

#[test]
fn a_shared_method_or_equation_is_told_before_a_shared_phrase() {
    let works = [
        titled(
            "Large eddy simulation of the flow in an office room",
            "We use LES with a wall model for the office room.",
        ),
        titled(
            "Wall-modelled LES of a channel",
            "Large-eddy simulation of the flow in an office room is costly.",
        ),
        titled(
            "Heat conduction in a slab",
            "The heat equation is solved in a slab.",
        ),
        titled(
            "Diffusion of a dye",
            "Fick's second law gives the spreading of the dye.",
        ),
    ];
    let c = concepts(&works);
    assert!(
        c[0].iter().any(|x| x.kind == TopicKind::Method),
        "{:?}",
        c[0]
    );
    let t = link_topics(&works, &[(0, 1), (2, 3)]);
    let les = t[0].as_ref().unwrap();
    assert_eq!(les.kind, TopicKind::Method, "{les:?}");
    assert!(
        les.name.to_lowercase().contains("eddy simulation"),
        "{les:?}"
    );
    // One equation under two fields' names.
    let heat = t[1].as_ref().unwrap();
    assert_eq!(heat.kind, TopicKind::Equation, "{heat:?}");
    assert!(heat.a.is_some() || heat.b.is_some(), "{heat:?}");
}

#[test]
fn one_method_under_two_names_links_two_works() {
    let works = [
        titled("Proper orthogonal decomposition of a cylinder wake", ""),
        titled("Principal component analysis of flow snapshots", ""),
    ];
    let t = link_topics(&works, &[(0, 1)]);
    let about = t[0].as_ref().unwrap();
    assert_eq!(about.kind, TopicKind::Method, "{about:?}");
    let names = format!("{:?} {:?}", about.a, about.b).to_lowercase();
    assert!(
        names.contains("proper orthogonal") && names.contains("principal component"),
        "{about:?}"
    );
}
