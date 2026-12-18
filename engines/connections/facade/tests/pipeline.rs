//! The engine's work through the bus with fake engines around it (design §16): profiles (E3),
//! registry and packs (E5, E6), sources (E7, recorded answers), edges (E8), cards (E4) and
//! explanations (E9) with recorded model answers (Replay).
#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    clippy::too_many_lines,
    clippy::needless_pass_by_value
)] // tests stop loudly; one fake world per test

use std::sync::Arc;

use ep_bus::{Bus, CommandError, Envelope, Permission, Spec, Stability};
use ep_connections::Connections;
use ep_connections::contract::profile::ProfileInfo;
use ep_connections::contract::work::{
    Discovery, LibraryMap, LinkTopics, MethodCard, PackNear, Reached, SourceRead,
};
use ep_connections::contract::{
    Channel, Edge, EdgeKind, Graph, MethodUse, PaperId, commands as cmd,
};
use ep_connections_adapter_pack::Library;
use ep_connections_core::fake::MemoryTables;
use parking_lot::Mutex;
use serde_json::{Value, json};

const BEM: &str = "00000000-0000-0000-0000-000000000001";
const HEAT: &str = "00000000-0000-0000-0000-000000000002";
/// A paper with a bibliography but no DOI, whose title no source knows.
const NO_DOI: &str = "00000000-0000-0000-0000-000000000003";

fn id(s: &str) -> PaperId {
    s.parse().unwrap()
}

fn paper_json(id: &str, title: &str) -> Value {
    json!({ "added_ms": 0, "air_gapped": false, "authors": [], "doi": null, "external": [],
        "file": { "hash": "7bd2fecb5c47bb46cdb16f962579ea18da8481e6290f7d20773178104b081c4a", "media_type": "application/pdf", "size": 1 },
        "id": id, "metadata_source": null, "opened_ms": null, "original_name": "x.pdf", "original_path": null,
        "pages": 1, "source_url": null, "tags": [], "title": title })
}

fn passage(paper: &str, n: u32, role: &str, title: &str, text: &str) -> Value {
    json!({ "id": format!("{paper}/{n}"), "paper": paper, "n": n, "section": format!("s{n}"),
        "section_title": title, "role": role, "kind": "text", "pages": [1, 1], "text": text, "quads": [] })
}

/// What the fake engines answer, and what they were asked.
#[derive(Default)]
struct World {
    network: bool,
    model: Option<String>,
    asked: Vec<String>,
}

fn reg(
    bus: &Bus,
    name: &'static str,
    f: impl Fn(Value) -> Result<Value, CommandError> + Send + Sync + 'static,
) {
    let f = Arc::new(f);
    bus.register(
        Spec {
            name,
            summary: "fake",
            stability: Stability::Experimental,
            permission: Permission::read(),
        },
        move |_cx, i: Value| {
            let f = Arc::clone(&f);
            async move { f(i) }
        },
    )
    .unwrap();
}

fn engine(world: Arc<Mutex<World>>, packs: &std::path::Path) -> Arc<Bus> {
    let bus = Arc::new(Bus::default());
    reg(&bus, "workspace.get_paper", |i| {
        let p = i["id"].as_str().unwrap().to_owned();
        let title = if p == BEM {
            "Boundary elements for a disk"
        } else {
            "Steady heat conduction in plates"
        };
        Ok(paper_json(&p, title))
    });
    reg(&bus, "workspace.list_papers", |_| {
        Ok(json!([paper_json(BEM, "a"), paper_json(HEAT, "b")]))
    });
    reg(&bus, "knowledge.index_paper", |_| Ok(json!({})));
    reg(&bus, "knowledge.passages", |i| {
        let p = i["paper"].as_str().unwrap();
        Ok(if p == BEM {
            json!([
                passage(
                    p,
                    0,
                    "introduction",
                    "1 Introduction",
                    "We solve Laplace's equation on the unit disk with the boundary element method (BEM) [3]. The BEM needs the boundary only."
                ),
                passage(
                    p,
                    1,
                    "method",
                    "2 Method",
                    "The boundary element method turns the problem into a boundary integral. Laplace's equation has a logarithmic kernel. The BEM matrix for Laplace's equation is dense."
                ),
            ])
        } else {
            json!([passage(
                p,
                0,
                "method",
                "2 Model",
                "In the steady state the temperature obeys the heat equation without its time derivative. The heat equation is solved on the plate. A finite element method discretises the heat equation."
            ),])
        })
    });
    reg(&bus, "knowledge.references", |i| {
        Ok(
            if i["paper"].as_str() == Some(BEM) || i["paper"].as_str() == Some(NO_DOI) {
                json!([{ "index": 2, "text": "Brebbia, The boundary element method for engineers, 1978.", "page": 9,
                "rect": { "page": 9, "x0": 0.0, "y0": 0.0, "x1": 1.0, "y1": 1.0 },
                "work": { "title": "The boundary element method for engineers", "ids": {} } }])
            } else {
                json!([])
            },
        )
    });
    reg(&bus, "document.citation_markers", |_| {
        Ok(
            json!([{ "text": "[3]", "quads": [], "entries": [2], "style": "bracket", "confidence": 1.0 }]),
        )
    });
    reg(&bus, "document.text", |_| {
        Err(CommandError::failed("bad_page", "none"))
    });
    reg(&bus, "document.contents", |_| {
        Err(CommandError::failed("no_object", "none"))
    });
    reg(&bus, "knowledge.sensitivity", |_| {
        Ok(json!({ "local_only": true }))
    });
    let w = Arc::clone(&world);
    reg(&bus, "inference.embedder", move |_| {
        Ok(w.lock()
            .model
            .clone()
            .map_or(Value::Null, |m| json!({ "model": m })))
    });
    reg(&bus, "inference.embed", |_| {
        Err(CommandError::failed("no_embedding_model", "none"))
    });
    let w = Arc::clone(&world);
    reg(&bus, "inference.complete", move |i| {
        let data = i["data"].as_str().unwrap_or("").to_owned();
        w.lock().asked.push(data.clone());
        // Recorded answers: a card with one good and one made-up quote; an explanation.
        let content = if i["messages"][0]["content"]
            .as_str()
            .unwrap_or("")
            .contains("method card")
            || i["messages"][1]["content"]
                .as_str()
                .unwrap_or("")
                .contains("method card")
        {
            json!({ "lines": [
                { "field": "core", "value": "a boundary integral equation", "quote": "turns the problem into a boundary integral" },
                { "field": "problem", "value": "made up", "quote": "this is not in the section at all" },
            ] })
        } else {
            json!({ "related": true, "sentence": "Both rest on Laplace's equation: A solves it with boundary elements, B as steady heat conduction.", "quotes": [1, 2] })
        };
        Ok(
            json!({ "content": content.to_string(), "model": "replay", "route_reason": "replay",
            "usage": { "prompt_tokens": 1, "completion_tokens": 1, "first_token_ms": 1, "total_ms": 1 } }),
        )
    });
    let w = Arc::clone(&world);
    reg(&bus, "knowledge.network_setting", move |_| {
        Ok(json!({ "allowed": w.lock().network, "air_gapped": false }))
    });
    reg(&bus, "knowledge.resolve_reference", |_| {
        Ok(
            json!({ "title": "The Boundary Element Method for Engineers", "ids": { "doi": "10.1/bem" }, "year": 1978,
            "abstract": "An introduction to the boundary element method for engineers." }),
        )
    });
    // A small citation graph, by DOI: who each work cites, and who cites it.
    let graph = |doi: &str| -> (Vec<&'static str>, Vec<&'static str>) {
        match doi {
            "10.1/start" => (vec!["10.1/r1", "10.1/r2"], vec!["10.1/c1"]),
            "10.1/r1" => (vec!["10.1/r11"], vec!["10.1/start", "10.1/c1"]),
            "10.1/r2" => (vec!["10.1/r1"], vec![]),
            "10.1/c1" => (vec!["10.1/start", "10.1/r1"], vec!["10.1/c11"]),
            "10.1/r11" => (vec!["10.1/r111"], vec![]),
            _ => (vec![], vec![]),
        }
    };
    let work = |doi: &str| {
        // The second reference is the library's other paper, by its title.
        let title = if doi == "10.1/r2" {
            "b".to_string()
        } else {
            format!("Work {doi}")
        };
        json!({ "ids": { "doi": doi }, "title": title, "abstract": format!("About {doi}.") })
    };
    for (name, refs) in [
        ("knowledge.work_references", true),
        ("knowledge.citing", false),
    ] {
        let w = Arc::clone(&world);
        reg(&bus, name, move |i| {
            let doi = i["work"]["ids"]["doi"].as_str().unwrap_or("").to_owned();
            let limit = i["limit"].as_u64().unwrap();
            w.lock().asked.push(format!("{name}:{doi}:{limit}"));
            let (r, c) = graph(&doi);
            Ok(json!(
                (if refs { r } else { c })
                    .into_iter()
                    .map(work)
                    .collect::<Vec<_>>()
            ))
        });
    }
    // No source knows the heat paper's title.
    reg(&bus, "knowledge.scholar_search", |i| {
        Ok(
            if i["query"].as_str().unwrap_or("").contains("Steady heat") {
                json!([])
            } else {
                json!([{ "ids": { "doi": "10.1/start" }, "title": i["query"] }])
            },
        )
    });
    let tables = Arc::new(MemoryTables::default());
    Connections::new(tables, Arc::new(Library::new(packs)))
        .register(&bus)
        .unwrap();
    bus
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

fn kind(e: &CommandError) -> String {
    match e {
        CommandError::Failed { kind, .. } => kind.clone(),
        other => format!("{other:?}"),
    }
}

#[tokio::test]
async fn profiling_the_library_finds_bem_and_steady_heat_on_one_equation() {
    let d = tempfile::tempdir().unwrap();
    let bus = engine(Arc::new(Mutex::new(World::default())), d.path());
    let infos: Vec<ProfileInfo> = call(&bus, cmd::PROFILE_LIBRARY, json!({})).await.unwrap();
    assert_eq!(infos.len(), 2);
    assert!(
        infos.iter().all(|i| i.vectors == 0 && i.embedder.is_none()),
        "no embedding model: no vectors"
    );
    let g: Graph = call(&bus, cmd::GRAPH, json!({})).await.unwrap();
    assert_eq!(g.edges.len(), 1, "{g:?}");
    let e = &g.edges[0];
    assert!(
        matches!(
            e.kind,
            EdgeKind::SameEquation | EdgeKind::MethodAppliedToProblem
        ),
        "{e:?}"
    );
    assert!(
        e.evidence
            .iter()
            .any(|q| q.quote.contains("Laplace's equation"))
    );
    // The link says what it stands on.
    assert!(
        e.shared
            .iter()
            .any(|s| s.channel == Channel::Equation && s.name.contains("Laplace")),
        "{:?}",
        e.shared
    );
    let uses: Vec<MethodUse> = call(&bus, cmd::METHODS, json!({ "paper": BEM }))
        .await
        .unwrap();
    assert!(
        uses.iter().any(|u| u.node == "m:boundary element method"),
        "{uses:?}"
    );
    // Profiling again keeps what is current.
    let again: ProfileInfo = call(&bus, cmd::PROFILE_PAPER, json!({ "paper": BEM }))
        .await
        .unwrap();
    assert_eq!(
        again.made_ms,
        infos.iter().find(|i| i.paper == id(BEM)).unwrap().made_ms
    );
}

#[tokio::test]
async fn an_explanation_is_kept_only_with_its_quotes_and_cards_drop_made_up_lines() {
    let d = tempfile::tempdir().unwrap();
    let world = Arc::new(Mutex::new(World::default()));
    let bus = engine(Arc::clone(&world), d.path());
    let _: Vec<ProfileInfo> = call(&bus, cmd::PROFILE_LIBRARY, json!({})).await.unwrap();
    let g: Graph = call(&bus, cmd::GRAPH, json!({})).await.unwrap();
    let e: Edge = call(&bus, cmd::EXPLAIN, json!({ "id": g.edges[0].id }))
        .await
        .unwrap();
    assert!(
        e.explanation
            .as_deref()
            .unwrap()
            .starts_with("Both rest on Laplace's equation")
    );
    let asked = world.lock().asked.len();
    let again: Edge = call(&bus, cmd::EXPLAIN, json!({ "id": g.edges[0].id }))
        .await
        .unwrap();
    assert_eq!(again.explanation, e.explanation);
    assert_eq!(
        world.lock().asked.len(),
        asked,
        "a kept explanation asks the model nothing"
    );
    let kept: Edge = call(&bus, cmd::EDGE, json!({ "id": g.edges[0].id }))
        .await
        .unwrap();
    assert_eq!(
        kept.explanation, e.explanation,
        "the edge keeps its sentence"
    );

    let c: MethodCard = call(
        &bus,
        cmd::CARD,
        json!({ "of": { "kind": "paper", "paper": BEM } }),
    )
    .await
    .unwrap();
    assert_eq!(c.lines.len(), 1, "{c:?}");
    assert_eq!(
        c.lines[0].quote,
        "turns the problem into a boundary integral"
    );
    assert_eq!(c.dropped, 1);
    assert!(
        world
            .lock()
            .asked
            .iter()
            .any(|d| d.contains("boundary integral")),
        "the section went as data"
    );
}

#[tokio::test]
async fn sources_are_read_only_with_the_network_and_kept_when_they_name_the_method() {
    let d = tempfile::tempdir().unwrap();
    let world = Arc::new(Mutex::new(World::default()));
    let bus = engine(Arc::clone(&world), d.path());
    let _: Vec<ProfileInfo> = call(&bus, cmd::PROFILE_LIBRARY, json!({})).await.unwrap();
    let off = call::<Vec<SourceRead>>(
        &bus,
        cmd::TRACE,
        json!({ "paper": BEM, "mention": "boundary element method" }),
    )
    .await;
    assert_eq!(kind(&off.unwrap_err()), "network_off");
    world.lock().network = true;
    let read: Vec<SourceRead> = call(&bus, cmd::TRACE, json!({ "paper": BEM, "mention": "BEM" }))
        .await
        .unwrap();
    assert_eq!(read.len(), 1, "{read:?}");
    assert!(read[0].kept, "{}", read[0].why);
    assert_eq!(read[0].entry, 2);
    assert_eq!(read[0].doi.as_deref(), Some("10.1/bem"));
    let unknown = call::<Vec<SourceRead>>(
        &bus,
        cmd::TRACE,
        json!({ "paper": BEM, "mention": "kriging" }),
    )
    .await;
    assert_eq!(kind(&unknown.unwrap_err()), "not_found");
    let kept: Vec<SourceRead> = call(&bus, cmd::SOURCES, json!({ "paper": BEM }))
        .await
        .unwrap();
    assert_eq!(kept, read, "what was read is kept for the paper");
}

#[tokio::test]
async fn a_folder_that_is_no_pack_is_refused_and_near_pages_need_a_profile() {
    let d = tempfile::tempdir().unwrap();
    let bus = engine(
        Arc::new(Mutex::new(World::default())),
        &d.path().join("packs"),
    );
    let none = call::<Vec<PackNear>>(&bus, cmd::PACK_NEAR, json!({ "paper": BEM })).await;
    assert_eq!(kind(&none.unwrap_err()), "no_profile");
    let bad = call::<Value>(
        &bus,
        cmd::PACK_INSTALL,
        json!({ "folder": d.path().join("nothing").to_str().unwrap() }),
    )
    .await;
    assert_eq!(kind(&bad.unwrap_err()), "no_pack");
}

#[tokio::test]
async fn the_map_has_only_the_papers_asked_and_says_which_are_not_profiled() {
    let d = tempfile::tempdir().unwrap();
    let bus = engine(Arc::new(Mutex::new(World::default())), d.path());
    let _: Vec<ProfileInfo> = call(&bus, cmd::PROFILE_LIBRARY, json!({})).await.unwrap();
    let all: LibraryMap = call(&bus, cmd::MAP, json!({})).await.unwrap();
    assert_eq!(all.papers.len(), 2);
    assert_eq!(all.edges.len(), 1, "{all:?}");
    let other = "00000000-0000-0000-0000-000000000009";
    let one: LibraryMap = call(&bus, cmd::MAP, json!({ "papers": [BEM, other] }))
        .await
        .unwrap();
    assert_eq!(one.papers.len(), 1);
    assert_eq!(one.papers[0].paper, id(BEM));
    assert!(one.edges.is_empty(), "an edge needs both papers on the map");
    assert_eq!(one.not_profiled, vec![id(other)]);
}

#[tokio::test]
async fn discover_walks_as_many_levels_as_asked_and_keeps_the_walk() {
    let d = tempfile::tempdir().unwrap();
    let world = Arc::new(Mutex::new(World::default()));
    let bus = engine(Arc::clone(&world), d.path());
    let ask = |levels: u8| json!({ "paper": BEM, "levels": levels, "per_work": 5 });

    // Nothing kept yet: the view opens empty and asks nothing.
    let none = call::<Discovery>(
        &bus,
        cmd::DISCOVER,
        json!({ "paper": BEM, "levels": 1, "per_work": 10, "kept_only": true }),
    )
    .await;
    assert!(none.is_err());
    // The network off: an error before anything is asked.
    let e = call::<Discovery>(&bus, cmd::DISCOVER, ask(1))
        .await
        .unwrap_err();
    assert!(format!("{e:?}").contains("network_off"), "{e:?}");
    assert_eq!(world.lock().asked, Vec::<String>::new());
    world.lock().network = true;

    // One level: the paper's own bibliography, its references at the source and the works
    // citing it.
    let at = |d: &Discovery, doi: &str| {
        d.works
            .iter()
            .position(|w| w.work.ids.doi.as_deref() == Some(doi))
            .unwrap_or_else(|| panic!("{doi} is not kept"))
    };
    let one: Discovery = call(&bus, cmd::DISCOVER, ask(1)).await.unwrap();
    let mut dois: Vec<&str> = one
        .works
        .iter()
        .map(|w| w.work.ids.doi.as_deref().unwrap())
        .collect();
    assert_eq!(dois[0], "10.1/start", "the paper first");
    dois.sort_unstable();
    assert_eq!(
        dois,
        vec!["10.1/bem", "10.1/c1", "10.1/r1", "10.1/r2", "10.1/start"]
    );
    assert_eq!(one.bibliography, 1, "its bibliography was read");
    assert_eq!(one.works[0].reached, Reached::Start);
    assert_eq!(one.works[at(&one, "10.1/bem")].reached, Reached::Reference);
    assert_eq!(one.works[at(&one, "10.1/c1")].reached, Reached::Citing);
    let c1 = at(&one, "10.1/c1");
    assert!(
        one.links.iter().any(|l| l.from == c1 && l.to == 0),
        "c1 cites the paper"
    );
    assert_eq!(
        one.works[at(&one, "10.1/r2")].in_library,
        Some(id(HEAT)),
        "a work in the library is marked"
    );
    assert!(
        one.works
            .iter()
            .all(|w| w.at.iter().all(|x| x.abs() <= 1.0))
    );
    assert!(
        one.works
            .windows(2)
            .skip(1)
            .all(|p| p[0].similarity >= p[1].similarity),
        "the most alike first"
    );
    assert!(one.near.iter().all(|l| l.a < l.b && l.b < one.works.len()));
    assert_eq!(
        world.lock().asked,
        vec![
            "knowledge.work_references:10.1/start:5",
            "knowledge.citing:10.1/start:5"
        ]
    );

    // Two levels: the works of level 1 are walked too, and no further.
    world.lock().asked.clear();
    let two: Discovery = call(&bus, cmd::DISCOVER, ask(2)).await.unwrap();
    let dois: Vec<&str> = two
        .works
        .iter()
        .map(|w| w.work.ids.doi.as_deref().unwrap())
        .collect();
    assert!(
        dois.contains(&"10.1/r11") && dois.contains(&"10.1/c11"),
        "{dois:?}"
    );
    assert!(
        !dois.contains(&"10.1/r111"),
        "level 3 was not asked: {dois:?}"
    );
    assert_eq!(
        dois.iter().filter(|d| **d == "10.1/r1").count(),
        1,
        "one record per work"
    );
    let asked = world.lock().asked.clone();
    assert_eq!(
        asked.len(),
        10,
        "the paper and its four works, twice each: {asked:?}"
    );
    assert!(asked.iter().all(|a| a.ends_with(":5")));
    let (r1, r2) = (at(&two, "10.1/r1"), at(&two, "10.1/r2"));
    assert!(
        two.links.iter().any(|l| l.from == r2 && l.to == r1),
        "r2 cites r1"
    );

    // Asked again: the walk kept is read, nothing is asked.
    world.lock().asked.clear();
    let kept: Discovery = call(&bus, cmd::DISCOVER, ask(2)).await.unwrap();
    assert_eq!(kept, two);
    assert_eq!(world.lock().asked, Vec::<String>::new());
    // The view opening asks nothing and shows the newest walk kept.
    let shown: Discovery = call(
        &bus,
        cmd::DISCOVER,
        json!({ "paper": BEM, "levels": 1, "per_work": 10, "kept_only": true }),
    )
    .await
    .unwrap();
    assert_eq!(shown.levels, 2);
    assert_eq!(world.lock().asked, Vec::<String>::new());
    // Walk anew when asked to.
    let _: Discovery = call(
        &bus,
        cmd::DISCOVER,
        json!({ "paper": BEM, "levels": 2, "per_work": 5, "again": true }),
    )
    .await
    .unwrap();
    assert_eq!(world.lock().asked.len(), 10);
    // No DOI and no source knows the title: walked from its bibliography alone.
    world.lock().asked.clear();
    let own: Discovery = call(
        &bus,
        cmd::DISCOVER,
        json!({ "paper": NO_DOI, "levels": 2, "per_work": 5 }),
    )
    .await
    .unwrap();
    assert_eq!(own.bibliography, 1);
    assert_eq!(own.works[1].work.ids.doi.as_deref(), Some("10.1/bem"));
    assert_eq!(
        world.lock().asked,
        vec![
            "knowledge.work_references:10.1/bem:5",
            "knowledge.citing:10.1/bem:5"
        ],
        "the paper itself is not asked of the sources"
    );
    // Out of range.
    assert!(
        call::<Discovery>(
            &bus,
            cmd::DISCOVER,
            json!({ "paper": BEM, "levels": 4, "per_work": 5 })
        )
        .await
        .is_err()
    );
}

#[tokio::test]
async fn more_is_walked_from_one_work_and_added_and_every_link_says_what_it_is_about() {
    let d = tempfile::tempdir().unwrap();
    let world = Arc::new(Mutex::new(World::default()));
    let bus = engine(Arc::clone(&world), d.path());
    world.lock().network = true;
    let kept = json!({ "paper": BEM, "levels": 1, "per_work": 5 });
    let one: Discovery = call(&bus, cmd::DISCOVER, kept.clone()).await.unwrap();
    let at = |d: &Discovery, doi: &str| {
        d.works
            .iter()
            .position(|w| w.work.ids.doi.as_deref() == Some(doi))
    };
    let r1 = at(&one, "10.1/r1").unwrap();
    assert!(at(&one, "10.1/r11").is_none());

    // Nothing kept for other choices: nothing to grow.
    let none = call::<Discovery>(
        &bus,
        cmd::DISCOVER_MORE,
        json!({ "paper": BEM, "levels": 2, "per_work": 5, "from": r1, "more_levels": 1, "more_per_work": 5 }),
    )
    .await;
    assert_eq!(kind(&none.unwrap_err()), "not_found");

    // Two levels from r1: its reference r11, then r11's reference r111.
    world.lock().asked.clear();
    let more: Discovery = call(
        &bus,
        cmd::DISCOVER_MORE,
        json!({ "paper": BEM, "levels": 1, "per_work": 5, "from": r1, "more_levels": 2, "more_per_work": 5 }),
    )
    .await
    .unwrap();
    assert_eq!(
        world.lock().asked,
        vec![
            "knowledge.work_references:10.1/r1:5",
            "knowledge.citing:10.1/r1:5",
            "knowledge.work_references:10.1/r11:5",
            "knowledge.citing:10.1/r11:5"
        ]
    );
    for w in &one.works {
        assert!(
            at(&more, w.work.ids.doi.as_deref().unwrap()).is_some(),
            "every work kept before stays"
        );
    }
    let (r1, r11, r111) = (
        at(&more, "10.1/r1").unwrap(),
        at(&more, "10.1/r11").expect("r11 added"),
        at(&more, "10.1/r111").expect("r111 added"),
    );
    assert!(more.works[r1].expanded);
    assert_eq!(more.works.iter().filter(|w| w.expanded).count(), 1);
    assert_eq!((more.works[r11].level, more.works[r111].level), (2, 3));
    assert_eq!(more.works[r111].via, Some(r11));
    assert_eq!(more.works[r111].reached, Reached::Reference);
    assert!(more.links.iter().any(|l| l.from == r1 && l.to == r11));
    assert_eq!(more.pool, one.pool + 2);
    assert_eq!(more.levels, 1, "it is the same walk, grown");
    // Kept: the walk read again is the grown one.
    let again: Discovery = call(&bus, cmd::DISCOVER, kept.clone()).await.unwrap();
    assert_eq!(again, more);

    // Out of range.
    let bad = call::<Discovery>(
        &bus,
        cmd::DISCOVER_MORE,
        json!({ "paper": BEM, "levels": 1, "per_work": 5, "from": 999, "more_levels": 1, "more_per_work": 5 }),
    )
    .await;
    assert_eq!(kind(&bad.unwrap_err()), "bad_input");

    // What the links are about: every citation and link of meaning once, asking nothing.
    world.lock().asked.clear();
    let topics: LinkTopics = call(&bus, cmd::DISCOVER_LINKS, kept).await.unwrap();
    assert_eq!(world.lock().asked, Vec::<String>::new());
    let n = more.works.len();
    assert!(
        topics
            .links
            .iter()
            .all(|l| l.a < n && l.b < n && l.a != l.b)
    );
    for c in &more.links {
        assert!(
            topics
                .links
                .iter()
                .any(|l| l.cites && l.a == c.from && l.b == c.to),
            "citation {c:?} is told"
        );
    }
    let told: usize = topics.topics.iter().map(|t| t.links).sum();
    assert_eq!(
        told,
        topics.links.iter().filter(|l| l.topic.is_some()).count()
    );
}
