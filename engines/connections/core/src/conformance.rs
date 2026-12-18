//! The promises of every port implementation (`CONTRACT.md`, *Ports*). Each check returns the
//! first broken promise as text, so the same suite runs against the fakes and the real adapters.

use ep_connections_contract::{
    Channel, ChannelScore, Edge, EdgeKind, Evidence, EvidenceSource, MethodNode, MethodUse,
    NodeName, NodeRelation, PackInfo, PaperId, Relation, Side,
};

use crate::ports::{PackShelf, Tables};
use ep_connections_contract::profile::{ParagraphRole, Profile, TextParagraph};

fn paper(n: u128) -> PaperId {
    PaperId::from_uuid(uuid::Uuid::from_u128(n))
}

fn ensure(ok: bool, what: &str) -> Result<(), String> {
    if ok { Ok(()) } else { Err(what.to_owned()) }
}

fn sample_edge(id: &str, a: PaperId, b: PaperId, confidence: f64) -> Edge {
    Edge {
        id: id.into(),
        a,
        b,
        kind: EdgeKind::SameEquation,
        confidence,
        channels: vec![
            ChannelScore {
                channel: Channel::Equation,
                score: 0.9,
            },
            ChannelScore {
                channel: Channel::Words,
                score: 0.25,
            },
        ],
        explanation: Some("Both solve Laplace's equation.".into()),
        shared: vec![ep_connections_contract::Shared {
            channel: Channel::Equation,
            name: "Laplace's equation".into(),
            a: Some("Δu = 0".into()),
            b: None,
            relation: None,
            steps: vec!["steady state".into()],
            cites: false,
            count: 0,
            score: 0.8,
        }],
        evidence: vec![
            Evidence {
                side: Side::A,
                source: EvidenceSource::Paper,
                paper: Some(a),
                page: Some(3),
                quote: "∇²φ = 0 in Ω".into(),
            },
            Evidence {
                side: Side::B,
                source: EvidenceSource::Paper,
                paper: Some(b),
                page: Some(1),
                quote: "the steady temperature satisfies ΔT = 0".into(),
            },
            Evidence {
                side: Side::Node,
                source: EvidenceSource::Pack,
                paper: None,
                page: None,
                quote: "is equivalently a solution of Laplace's equation".into(),
            },
        ],
    }
}

fn sample_node() -> MethodNode {
    MethodNode {
        id: "pca".into(),
        name: "principal component analysis".into(),
        names: vec![
            NodeName {
                name: "PCA".into(),
                field: Some("statistics".into()),
                seen_in: None,
            },
            NodeName {
                name: "proper orthogonal decomposition".into(),
                field: Some("fluid dynamics".into()),
                seen_in: Some("pack:core/Proper orthogonal decomposition".into()),
            },
        ],
        relations: vec![NodeRelation {
            relation: Relation::Equivalent,
            node: "eof".into(),
        }],
        papers: vec![paper(1)],
    }
}

/// Tables: an empty store answers empty; edges, nodes, method uses and profiles come back as
/// they were kept, by id and by paper; a second write with the same id replaces the first.
///
/// # Errors
/// The first promise broken, in words.
pub fn tables(t: &dyn Tables) -> Result<(), String> {
    let err = |e: crate::ports::PortError| e.0;
    let (p1, p2, p3) = (paper(1), paper(2), paper(3));
    ensure(
        t.edges().map_err(err)?.is_empty(),
        "a new store has no edges",
    )?;
    ensure(
        t.edge("none").map_err(err)?.is_none(),
        "an unknown edge is None",
    )?;
    ensure(
        t.node("none").map_err(err)?.is_none(),
        "an unknown node is None",
    )?;
    ensure(
        t.node_count().map_err(err)? == 0,
        "a new store has no nodes",
    )?;
    ensure(
        t.profiled().map_err(err)?.is_empty(),
        "a new store has no profiles",
    )?;
    ensure(
        t.method_uses(p1).map_err(err)?.is_empty(),
        "a new store has no method uses",
    )?;

    let e12 = sample_edge("e12", p1, p2, 0.8);
    let e23 = sample_edge("e23", p2, p3, 0.4);
    t.put_edge(&e12).map_err(err)?;
    t.put_edge(&e23).map_err(err)?;
    ensure(
        t.edge("e12").map_err(err)? == Some(e12.clone()),
        "an edge comes back as kept, evidence in order",
    )?;
    ensure(t.edges().map_err(err)?.len() == 2, "two edges kept")?;
    let mut of2: Vec<String> = t
        .edges_of(p2)
        .map_err(err)?
        .into_iter()
        .map(|e| e.id)
        .collect();
    of2.sort();
    ensure(
        of2 == ["e12", "e23"],
        "edges_of finds the paper on either side",
    )?;
    ensure(
        t.edges_of(p1).map_err(err)?.len() == 1,
        "edges_of leaves out other papers' edges",
    )?;
    let mut changed = e12.clone();
    changed.kind = EdgeKind::Related;
    changed.confidence = 0.3;
    changed.evidence.truncate(1);
    changed.explanation = None;
    t.put_edge(&changed).map_err(err)?;
    ensure(
        t.edge("e12").map_err(err)? == Some(changed),
        "a second write replaces the edge and its evidence",
    )?;
    ensure(
        t.edges().map_err(err)?.len() == 2,
        "replacing keeps one edge per id",
    )?;

    nodes_uses_and_profiles(t)
}

fn nodes_uses_and_profiles(t: &dyn Tables) -> Result<(), String> {
    let err = |e: crate::ports::PortError| e.0;
    let (p1, p2) = (paper(1), paper(2));
    let node = sample_node();
    t.put_node(&node).map_err(err)?;
    ensure(
        t.node("pca").map_err(err)? == Some(node.clone()),
        "a node comes back with names, relations and papers",
    )?;
    let mut renamed = node;
    renamed.names.truncate(1);
    renamed.relations.clear();
    t.put_node(&renamed).map_err(err)?;
    ensure(
        t.node("pca").map_err(err)? == Some(renamed),
        "a second write replaces the node",
    )?;
    ensure(t.node_count().map_err(err)? == 1, "one node")?;

    let late = MethodUse {
        node: "pca".into(),
        name_here: "POD".into(),
        page: 7,
        quote: "proper orthogonal decomposition (POD)".into(),
    };
    let early = MethodUse {
        node: "pca".into(),
        name_here: "POD".into(),
        page: 2,
        quote: "POD modes".into(),
    };
    t.put_method_use(p1, &late).map_err(err)?;
    t.put_method_use(p1, &early).map_err(err)?;
    t.put_method_use(p1, &early).map_err(err)?;
    ensure(
        t.method_uses(p1).map_err(err)? == vec![early, late],
        "method uses in page order, each once",
    )?;
    ensure(
        t.method_uses(p2).map_err(err)?.is_empty(),
        "method uses are per paper",
    )?;

    t.put_profile(p2, 1, 10).map_err(err)?;
    t.put_profile(p1, 1, 20).map_err(err)?;
    t.put_profile(p1, 2, 30).map_err(err)?;
    ensure(
        t.profiled().map_err(err)? == vec![p1, p2],
        "profiled papers once each, in id order",
    )?;
    profile_data_and_memos(t)
}

fn sample_profile(p: PaperId, made_ms: i64) -> Profile {
    Profile {
        paper: p,
        version: 1,
        title: Some("A title".into()),
        own_keys: vec!["title:title".into()],
        paragraphs: vec![TextParagraph {
            n: 0,
            role: ParagraphRole::Method,
            section: "Method".into(),
            pages: [1, 2],
            text: "We use the boundary element method.".into(),
        }],
        vectors: vec![vec![0.6, 0.8]],
        embedder: Some("e5".into()),
        equations: vec![],
        mentions: vec![],
        terms: vec![("boundary".into(), 2)],
        sources: vec![],
        markers: vec![],
        references: vec![],
        lines: vec![(2, "∇²u = 0".into())],
        formulas: vec![],
        made_ms,
    }
}

fn profile_data_and_memos(t: &dyn Tables) -> Result<(), String> {
    let err = |e: crate::ports::PortError| e.0;
    let (p1, p2) = (paper(1), paper(2));
    ensure(
        t.profile_data(p1).map_err(err)?.is_none(),
        "no profile data yet",
    )?;
    let a = sample_profile(p1, 40);
    t.put_profile_data(&a).map_err(err)?;
    t.put_profile_data(&sample_profile(p2, 41)).map_err(err)?;
    ensure(
        t.profile_data(p1).map_err(err)? == Some(a),
        "a profile comes back whole, vectors included",
    )?;
    ensure(
        t.profiles()
            .map_err(err)?
            .iter()
            .map(|p| p.paper)
            .collect::<Vec<_>>()
            == vec![p1, p2],
        "profiles in paper order",
    )?;
    ensure(
        t.profiled().map_err(err)? == vec![p1, p2],
        "kept profiles count as profiled",
    )?;
    ensure(t.memo("card", "k").map_err(err)?.is_none(), "no memo yet")?;
    t.put_memo("card", "k", "one").map_err(err)?;
    t.put_memo("card", "k", "two").map_err(err)?;
    t.put_memo("explanation", "k", "three").map_err(err)?;
    ensure(
        t.memo("card", "k").map_err(err)?.as_deref() == Some("two"),
        "a memo is replaced, per kind",
    )?;
    ensure(
        t.memo("explanation", "k").map_err(err)?.as_deref() == Some("three"),
        "kinds are apart",
    )?;
    Ok(())
}

/// The promises of replacing all edges and all methods at once (run on a fresh store).
///
/// # Errors
/// The first promise broken.
pub fn replacing(t: &dyn Tables) -> Result<(), String> {
    let err = |e: crate::ports::PortError| e.0;
    let (p1, p2, p3) = (paper(1), paper(2), paper(3));
    t.put_edge(&sample_edge("old", p1, p2, 0.9)).map_err(err)?;
    let new = vec![
        sample_edge("e13", p1, p3, 0.7),
        sample_edge("e23", p2, p3, 0.2),
    ];
    t.replace_edges(&new).map_err(err)?;
    let mut ids: Vec<String> = t.edges().map_err(err)?.into_iter().map(|e| e.id).collect();
    ids.sort();
    ensure(
        ids == ["e13", "e23"],
        "replace_edges leaves only the new edges",
    )?;
    ensure(
        t.edge("e13").map_err(err)? == Some(new[0].clone()),
        "replaced edges keep their evidence",
    )?;
    t.put_node(&sample_node()).map_err(err)?;
    let mut other = sample_node();
    other.id = "kriging".into();
    let u = MethodUse {
        node: "kriging".into(),
        name_here: "kriging".into(),
        page: 3,
        quote: "by kriging".into(),
    };
    t.replace_methods(&[other.clone()], &[(p2, u.clone())])
        .map_err(err)?;
    ensure(t.node("pca").map_err(err)?.is_none(), "old nodes go")?;
    ensure(
        t.node("kriging").map_err(err)? == Some(other),
        "new nodes come",
    )?;
    ensure(
        t.node_count().map_err(err)? == 1,
        "one node after replacing",
    )?;
    ensure(t.method_uses(p2).map_err(err)? == vec![u], "new uses come")?;
    ensure(t.method_uses(p1).map_err(err)?.is_empty(), "old uses go")?;
    Ok(())
}

/// Packs a shelf test can expect.
#[must_use]
pub fn sample_packs() -> Vec<PackInfo> {
    vec![
        PackInfo {
            id: "fluids".into(),
            name: "Fluids and CFD".into(),
            version: "1".into(),
            pages: 3_000,
            paragraphs: 70_000,
            bytes: 0,
        },
        PackInfo {
            id: "core".into(),
            name: "Core".into(),
            version: "2026-12".into(),
            pages: 5_000,
            paragraphs: 125_000,
            bytes: 0,
        },
    ]
}

/// A shelf lists the packs it holds, in id order. `bytes` is not compared: it is what the files
/// take on disk.
///
/// # Errors
/// The first promise broken, in words.
pub fn shelf(s: &dyn PackShelf, holds: &[PackInfo]) -> Result<(), String> {
    let got = s.packs().map_err(|e| e.0)?;
    let mut want = holds.to_vec();
    want.sort_by(|a, b| a.id.cmp(&b.id));
    let strip = |p: &PackInfo| {
        (
            p.id.clone(),
            p.name.clone(),
            p.version.clone(),
            p.pages,
            p.paragraphs,
        )
    };
    ensure(
        got.iter().map(strip).collect::<Vec<_>>() == want.iter().map(strip).collect::<Vec<_>>(),
        "the shelf lists its packs in id order, as their manifests say",
    )
}
