//! Connections conformance through the bus (`CONTRACT.md`): the same promises with the fake
//! ports and with the real store adapter.
#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    clippy::many_single_char_names
)] // tests stop loudly

use std::sync::Arc;

use ep_bus::{Bus, CommandError, Envelope};
use ep_connections::Connections;
use ep_connections::contract::{
    Edge, EdgeKind, Graph, MethodNode, MethodUse, PackInfo, PaperId, Status, commands as cmd,
    errors,
};
use ep_connections_adapter_store::{PackFolder, StoreTables};
use ep_connections_core::fake::{FixedPacks, MemoryTables};
use ep_connections_core::ports::{PackShelf, Tables};
use serde_json::{Value, json};

fn paper(n: u8) -> PaperId {
    format!("00000000-0000-0000-0000-0000000000{n:02}")
        .parse()
        .unwrap()
}

fn edge(id: &str, a: u8, b: u8, kind: EdgeKind, confidence: f64) -> Edge {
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

async fn call<T: serde::de::DeserializeOwned>(
    bus: &Bus,
    name: &str,
    input: Value,
) -> Result<T, CommandError> {
    bus.call(Envelope::new(name, input))
        .await
        .map(|v| serde_json::from_value(v).expect("output matches the contract"))
}

fn kind(e: &CommandError) -> &str {
    match e {
        CommandError::Failed { kind, .. } => kind,
        _ => "other",
    }
}

/// A way of building the engine: its name, tables and pack shelf.
type Engine = (&'static str, Arc<dyn Tables>, Arc<dyn PackShelf>);

/// Both ways of building the engine: fakes, and the real tables in a temp folder.
fn engines(dir: &std::path::Path) -> Vec<Engine> {
    vec![
        (
            "fakes",
            Arc::new(MemoryTables::default()),
            Arc::new(FixedPacks::default()),
        ),
        (
            "store",
            Arc::new(StoreTables::open(dir).unwrap()),
            Arc::new(PackFolder::new(dir.join("packs"))),
        ),
    ]
}

fn bus_with(tables: Arc<dyn Tables>, packs: Arc<dyn PackShelf>) -> Arc<Bus> {
    let bus = Arc::new(Bus::default());
    Connections::new(tables, packs).register(&bus).unwrap();
    bus
}

#[tokio::test]
async fn an_empty_engine_answers_empty() {
    let d = tempfile::tempdir().unwrap();
    for (name, tables, packs) in engines(d.path()) {
        let bus = bus_with(tables, packs);
        let s: Status = call(&bus, cmd::STATUS, json!({})).await.unwrap();
        assert_eq!(s, Status::default(), "{name}");
        let g: Graph = call(&bus, cmd::GRAPH, json!({})).await.unwrap();
        assert_eq!(g, Graph::default(), "{name}");
        let r: Vec<Edge> = call(&bus, cmd::RELATED, json!({ "paper": paper(1) }))
            .await
            .unwrap();
        assert!(r.is_empty(), "{name}");
        let m: Vec<MethodUse> = call(&bus, cmd::METHODS, json!({ "paper": paper(1) }))
            .await
            .unwrap();
        assert!(m.is_empty(), "{name}");
        let p: Vec<PackInfo> = call(&bus, cmd::PACKS, Value::Null).await.unwrap();
        assert!(p.is_empty(), "{name}");
    }
}

#[tokio::test]
async fn kept_edges_come_back_strongest_first_and_filtered() {
    let d = tempfile::tempdir().unwrap();
    for (name, tables, packs) in engines(d.path()) {
        tables
            .put_edge(&edge("e1", 1, 2, EdgeKind::SameEquation, 0.9))
            .unwrap();
        tables
            .put_edge(&edge("e2", 3, 1, EdgeKind::SameMethodOtherNames, 0.6))
            .unwrap();
        tables
            .put_edge(&edge("e3", 2, 3, EdgeKind::Related, 0.1))
            .unwrap();
        tables.put_profile(paper(1), 1, 0).unwrap();
        let bus = bus_with(tables, packs);
        let r: Vec<Edge> = call(&bus, cmd::RELATED, json!({ "paper": paper(1) }))
            .await
            .unwrap();
        assert_eq!(
            r.iter().map(|e| e.id.as_str()).collect::<Vec<_>>(),
            ["e1", "e2"],
            "{name}"
        );
        let r: Vec<Edge> = call(&bus, cmd::RELATED, json!({ "paper": paper(1), "limit": 1 }))
            .await
            .unwrap();
        assert_eq!(r.len(), 1, "{name}");
        let g: Graph = call(&bus, cmd::GRAPH, json!({ "min_confidence": 0.5 }))
            .await
            .unwrap();
        assert_eq!(g.edges.len(), 2, "{name}");
        assert_eq!(g.papers, vec![paper(1), paper(2), paper(3)], "{name}");
        let g: Graph = call(
            &bus,
            cmd::GRAPH,
            json!({ "kinds": ["same_method_other_names"] }),
        )
        .await
        .unwrap();
        assert_eq!(g.edges.len(), 1, "{name}");
        let s: Status = call(&bus, cmd::STATUS, json!({ "papers": [paper(2)] }))
            .await
            .unwrap();
        assert_eq!((s.profiled, s.edges), (0, 2), "{name}");
        let e: Edge = call(&bus, cmd::EDGE, json!({ "id": "e2" })).await.unwrap();
        assert_eq!(e.kind, EdgeKind::SameMethodOtherNames, "{name}");
    }
}

#[tokio::test]
async fn errors_follow_the_contract() {
    let d = tempfile::tempdir().unwrap();
    for (name, tables, packs) in engines(d.path()) {
        let bus = bus_with(tables, packs);
        let e = call::<Edge>(&bus, cmd::EDGE, json!({ "id": "nothing" }))
            .await
            .unwrap_err();
        assert_eq!(kind(&e), errors::NOT_FOUND, "{name}");
        let e = call::<MethodNode>(&bus, cmd::METHOD, json!({ "node": "nothing" }))
            .await
            .unwrap_err();
        assert_eq!(kind(&e), errors::NOT_FOUND, "{name}");
        let e = call::<Vec<Edge>>(&bus, cmd::RELATED, json!({ "paper": paper(1), "limit": 0 }))
            .await
            .unwrap_err();
        assert_eq!(kind(&e), errors::BAD_INPUT, "{name}");
        let e = call::<Graph>(&bus, cmd::GRAPH, json!({ "min_confidence": 2.0 }))
            .await
            .unwrap_err();
        assert_eq!(kind(&e), errors::BAD_INPUT, "{name}");
    }
}

#[tokio::test]
async fn a_method_node_comes_back_with_its_names() {
    let d = tempfile::tempdir().unwrap();
    for (name, tables, packs) in engines(d.path()) {
        let node: MethodNode = serde_json::from_value(json!({
            "id": "pca", "name": "principal component analysis",
            "names": [{ "name": "POD", "field": "fluid dynamics" }, { "name": "EOF", "field": "climate science" }],
            "relations": [{ "relation": "equivalent", "node": "kl" }], "papers": [paper(4)]
        }))
        .unwrap();
        tables.put_node(&node).unwrap();
        tables
            .put_method_use(
                paper(4),
                &MethodUse {
                    node: "pca".into(),
                    name_here: "POD".into(),
                    page: 3,
                    quote: "POD modes".into(),
                },
            )
            .unwrap();
        let bus = bus_with(tables, packs);
        let got: MethodNode = call(&bus, cmd::METHOD, json!({ "node": "pca" }))
            .await
            .unwrap();
        assert_eq!(got, node, "{name}");
        let uses: Vec<MethodUse> = call(&bus, cmd::METHODS, json!({ "paper": paper(4) }))
            .await
            .unwrap();
        assert_eq!(uses.len(), 1, "{name}");
        let s: Status = call(&bus, cmd::STATUS, json!({})).await.unwrap();
        assert_eq!(s.nodes, 1, "{name}");
    }
}
