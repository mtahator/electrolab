//! Queries over edges (`CONTRACT.md`, *Guarantees*): strongest first, a paper's related edges,
//! the graph with its filters.

use std::cmp::Ordering;
use std::collections::BTreeSet;

use ep_connections_contract::{Edge, Graph, GraphQuery, PaperId};

/// Related edges given when no limit is asked for.
pub const DEFAULT_LIMIT: usize = 10;
/// The most related edges given at once.
pub const MAX_LIMIT: usize = 100;

/// An input out of its range.
#[derive(Debug, PartialEq, Eq, thiserror::Error)]
#[error("{0}")]
pub struct BadInput(pub String);

/// Highest confidence first; ties by edge id, so the order never depends on storage.
fn stronger(x: &Edge, y: &Edge) -> Ordering {
    y.confidence
        .total_cmp(&x.confidence)
        .then_with(|| x.id.cmp(&y.id))
}

/// Sort edges strongest first.
pub fn strongest_first(edges: &mut [Edge]) {
    edges.sort_by(stronger);
}

/// The strongest edges of `paper`, at most `limit` (10 when missing, at most 100).
///
/// # Errors
/// A limit of 0.
pub fn related(
    mut edges: Vec<Edge>,
    paper: PaperId,
    limit: Option<usize>,
) -> Result<Vec<Edge>, BadInput> {
    let limit = match limit {
        Some(0) => return Err(BadInput("limit must be at least 1".into())),
        Some(n) => n.min(MAX_LIMIT),
        None => DEFAULT_LIMIT,
    };
    edges.retain(|e| e.a == paper || e.b == paper);
    strongest_first(&mut edges);
    edges.truncate(limit);
    Ok(edges)
}

/// The edges kept by `q`, strongest first, and every paper they touch.
///
/// # Errors
/// A minimum confidence outside 0–1.
pub fn graph(mut edges: Vec<Edge>, q: &GraphQuery) -> Result<Graph, BadInput> {
    if let Some(m) = q.min_confidence
        && !(0.0..=1.0).contains(&m)
    {
        return Err(BadInput(format!(
            "min_confidence must be within 0–1, not {m}"
        )));
    }
    let papers: Option<BTreeSet<PaperId>> = q.papers.as_ref().map(|p| p.iter().copied().collect());
    edges.retain(|e| {
        papers
            .as_ref()
            .is_none_or(|p| p.contains(&e.a) && p.contains(&e.b))
            && q.kinds.as_ref().is_none_or(|k| k.contains(&e.kind))
            && q.min_confidence.is_none_or(|m| e.confidence >= m)
    });
    strongest_first(&mut edges);
    let papers: BTreeSet<PaperId> = edges.iter().flat_map(|e| [e.a, e.b]).collect();
    Ok(Graph {
        papers: papers.into_iter().collect(),
        edges,
    })
}

#[cfg(test)]
mod tests {
    use ep_connections_contract::EdgeKind;

    use super::*;

    fn paper(n: u128) -> PaperId {
        PaperId::from_uuid(uuid::Uuid::from_u128(n))
    }

    fn edge(id: &str, a: u128, b: u128, kind: EdgeKind, confidence: f64) -> Edge {
        Edge {
            id: id.into(),
            a: paper(a),
            b: paper(b),
            kind,
            confidence,
            channels: vec![],
            explanation: None,
            shared: Vec::new(),
            evidence: vec![],
        }
    }

    fn sample() -> Vec<Edge> {
        vec![
            edge("e3", 1, 4, EdgeKind::Related, 0.2),
            edge("e1", 1, 2, EdgeKind::SameEquation, 0.9),
            edge("e2", 3, 1, EdgeKind::SameMethod, 0.5),
            edge("e0", 2, 3, EdgeKind::SameMethod, 0.5),
        ]
    }

    fn ids(edges: &[Edge]) -> Vec<&str> {
        edges.iter().map(|e| e.id.as_str()).collect()
    }

    #[test]
    fn related_edges_are_the_strongest_of_that_paper_first() {
        let r = related(sample(), paper(1), None).unwrap_or_default();
        assert_eq!(
            ids(&r),
            ["e1", "e2", "e3"],
            "paper 1 on either side, strongest first"
        );
        let r = related(sample(), paper(1), Some(2)).unwrap_or_default();
        assert_eq!(ids(&r), ["e1", "e2"]);
        assert!(
            related(sample(), paper(1), Some(0)).is_err(),
            "a limit of 0 is refused"
        );
        let many: Vec<Edge> = (0..150)
            .map(|i| edge(&format!("x{i:03}"), 1, 2, EdgeKind::Related, 0.1))
            .collect();
        assert_eq!(
            related(many, paper(1), Some(500)).unwrap_or_default().len(),
            MAX_LIMIT
        );
    }

    #[test]
    fn equal_confidence_is_ordered_by_edge_id() {
        let g = graph(sample(), &GraphQuery::default()).unwrap_or_default();
        assert_eq!(ids(&g.edges), ["e1", "e0", "e2", "e3"]);
        assert_eq!(g.papers, vec![paper(1), paper(2), paper(3), paper(4)]);
    }

    #[test]
    fn the_graph_keeps_only_what_the_filters_allow() {
        let q = GraphQuery {
            papers: Some(vec![paper(1), paper(2), paper(3)]),
            kinds: Some(vec![EdgeKind::SameMethod]),
            min_confidence: None,
        };
        let g = graph(sample(), &q).unwrap_or_default();
        assert_eq!(
            ids(&g.edges),
            ["e0", "e2"],
            "only same-method edges between the papers asked"
        );
        let q = GraphQuery {
            min_confidence: Some(0.5),
            ..GraphQuery::default()
        };
        let g = graph(sample(), &q).unwrap_or_default();
        assert_eq!(ids(&g.edges), ["e1", "e0", "e2"]);
        assert_eq!(
            g.papers,
            vec![paper(1), paper(2), paper(3)],
            "paper 4 has no edge kept"
        );
        for bad in [-0.1, 1.5, f64::NAN] {
            let q = GraphQuery {
                min_confidence: Some(bad),
                ..GraphQuery::default()
            };
            assert!(graph(sample(), &q).is_err(), "{bad} is refused");
        }
    }

    #[test]
    fn nothing_kept_answers_empty() {
        assert_eq!(graph(vec![], &GraphQuery::default()), Ok(Graph::default()));
        assert_eq!(related(vec![], paper(1), None), Ok(vec![]));
    }
}
