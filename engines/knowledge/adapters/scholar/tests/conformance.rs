//! Every source read into one `Work` from recorded replies; the client's cache, retries, rate
//! limits and log (KNO.7). No live service is called.

use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use ep_knowledge_adapter_scholar::{Fetch, Lookup, OnEntry, Recorded, Reply, Scholar, parse, url};
use ep_knowledge_contract::{NetworkEntry, ScholarName, Work};
use futures::future::BoxFuture;

const RAISSI: &str = "10.1016/j.jcp.2018.10.045";

fn replies() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../../fixtures/replay/scholar")
}

fn scholar() -> (Scholar, Arc<Recorded>) {
    let r = Arc::new(Recorded::new(replies()));
    assert!(r.len() >= 9, "recorded replies: {}", r.len());
    (
        Scholar::new(r.clone(), None).backoff(Duration::from_millis(1)),
        r,
    )
}

#[tokio::test(start_paused = true)]
async fn a_doi_is_read_from_crossref_and_openalex_into_one_work() {
    let (s, _) = scholar();
    let w = s
        .by_doi(&format!("https://doi.org/{RAISSI}"))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(w.ids.doi.as_deref(), Some(RAISSI));
    assert_eq!(w.ids.openalex.as_deref(), Some("W2899283552"));
    assert!(w.title.starts_with("Physics-informed neural networks"));
    assert_eq!(w.authors[0], "M. Raissi");
    assert_eq!(w.year, Some(2019));
    assert_eq!(w.venue.as_deref(), Some("Journal of Computational Physics"));
    assert!(
        w.r#abstract
            .as_deref()
            .unwrap()
            .starts_with("We introduce physics-informed neural networks")
    );
    assert_eq!(
        w.links.doi.as_deref(),
        Some("https://doi.org/10.1016/j.jcp.2018.10.045")
    );
    // Not open access: no PDF link, and the text-mining link of Crossref is not taken for one.
    assert!(!w.open_access && w.links.pdf.is_none());
    assert_eq!(w.cited_by, Some(11000));
    assert_eq!(
        w.sources,
        vec![ScholarName::Crossref, ScholarName::OpenAlex]
    );
}

#[tokio::test(start_paused = true)]
async fn an_arxiv_id_is_read_from_the_atom_feed() {
    let (s, _) = scholar();
    let w = s.by_arxiv("arXiv:2111.12066v2").await.unwrap().unwrap();
    assert_eq!(w.ids.arxiv.as_deref(), Some("2111.12066"));
    assert_eq!(
        w.title,
        "Physics Informed Neural Networks for Control Oriented Thermal Modeling of Buildings"
    );
    assert_eq!(
        w.authors,
        vec!["Gargya Gokhale", "Bert Claessens", "Chris Develder"]
    );
    assert_eq!(w.year, Some(2021));
    assert_eq!(w.ids.doi.as_deref(), Some("10.1016/j.apenergy.2022.118852"));
    assert_eq!(
        w.links.pdf.as_deref(),
        Some("http://arxiv.org/pdf/2111.12066v2")
    );
    assert!(w.open_access);
    assert!(w.r#abstract.unwrap().contains("buildings & their control"));
    assert_eq!(w.venue.as_deref(), Some("Applied Energy 314 (2022) 118852"));
}

#[tokio::test(start_paused = true)]
async fn a_title_is_taken_only_when_it_matches() {
    let (s, r) = scholar();
    // OpenAlex answers a different paper ("Is attention all you need for vision?"): passed over;
    // Semantic Scholar's is the one.
    let w = s
        .by_title("Attention is all you need", Some("Vaswani"), Some(2017))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(w.title, "Attention is All you Need");
    assert_eq!(w.ids.arxiv.as_deref(), Some("1706.03762"));
    assert_eq!(w.sources, vec![ScholarName::SemanticScholar]);
    assert_eq!(r.asked().len(), 2);
    // A year two off is not the same work.
    let (s, _) = scholar();
    assert!(
        s.by_title("Attention is all you need", Some("Vaswani"), Some(2020))
            .await
            .unwrap()
            .is_none()
    );
}

#[tokio::test(start_paused = true)]
async fn a_reference_is_resolved_by_what_it_gives() {
    let (s, _) = scholar();
    let both = Lookup {
        doi: Some(RAISSI.into()),
        ..Lookup::default()
    };
    assert_eq!(
        s.resolve(&both)
            .await
            .unwrap()
            .unwrap()
            .ids
            .openalex
            .as_deref(),
        Some("W2899283552")
    );
    let arxiv = Lookup {
        arxiv: Some("2111.12066".into()),
        title: Some("ignored".into()),
        ..Lookup::default()
    };
    assert_eq!(s.resolve(&arxiv).await.unwrap().unwrap().year, Some(2021));
    let nothing = Lookup {
        title: Some("A paper no source knows about at all".into()),
        ..Lookup::default()
    };
    assert!(s.resolve(&nothing).await.unwrap().is_none());
}

#[tokio::test(start_paused = true)]
async fn citing_and_related_papers_come_from_openalex() {
    let (s, _) = scholar();
    let w = s.by_doi(RAISSI).await.unwrap().unwrap();
    let citing = s.citing(&w, 10).await.unwrap();
    assert_eq!(citing.len(), 1);
    assert_eq!(citing[0].ids.arxiv.as_deref(), Some("2111.12066"));
    assert_eq!(
        citing[0].links.pdf.as_deref(),
        Some("https://arxiv.org/pdf/2111.12066")
    );
    let related = s.related(&w, 5).await.unwrap();
    let titles: Vec<&str> = related.iter().map(|w| w.title.as_str()).collect();
    assert_eq!(
        titles,
        vec![
            "DeepXDE: A Deep Learning Library for Solving Differential Equations",
            "Physics-informed machine learning"
        ]
    );
    assert!(related[0].open_access && !related[1].open_access);
}

#[tokio::test(start_paused = true)]
async fn europe_pmc_is_read_with_its_free_copy() {
    let (s, _) = scholar();
    let l = s
        .search(
            "DOI:10.1038/s41586-021-03819-2",
            &[ScholarName::EuropePmc],
            5,
        )
        .await
        .unwrap();
    let w = &l[0];
    assert_eq!(
        w.title,
        "Highly accurate protein structure prediction with AlphaFold"
    );
    assert_eq!(w.ids.pmid.as_deref(), Some("34265844"));
    assert_eq!(w.ids.pmcid.as_deref(), Some("PMC8371605"));
    assert_eq!(w.authors, vec!["Jumper J", "Evans R", "Pritzel A"]);
    assert_eq!(w.venue.as_deref(), Some("Nature"));
    assert_eq!(
        w.links.pdf.as_deref(),
        Some("https://europepmc.org/articles/PMC8371605?pdf=render")
    );
    assert!(w.open_access);
    assert!(
        w.r#abstract
            .as_deref()
            .unwrap()
            .contains("and understanding their"),
        "tags are taken out"
    );
}

#[test]
fn ids_are_cleaned_and_works_merged() {
    assert_eq!(
        parse::clean_doi("https://doi.org/10.1000/ABC"),
        "10.1000/abc"
    );
    assert_eq!(
        parse::clean_arxiv("http://arxiv.org/abs/2111.12066v2"),
        "2111.12066"
    );
    assert_eq!(parse::clean_arxiv("hep-th/9901001v3"), "hep-th/9901001");
    assert_eq!(parse::clean_arxiv("2111.12066"), "2111.12066");
    let a = Work {
        title: "T".into(),
        year: Some(2020),
        cited_by: Some(3),
        sources: vec![ScholarName::Crossref],
        ..Work::default()
    };
    let mut b = Work {
        title: "Other".into(),
        r#abstract: Some("A".into()),
        cited_by: Some(9),
        sources: vec![ScholarName::OpenAlex],
        ..Work::default()
    };
    b.ids.doi = Some("10.1/x".into());
    let m = parse::merge(a, b);
    assert_eq!(
        (m.title.as_str(), m.year, m.cited_by),
        ("T", Some(2020), Some(9))
    );
    assert_eq!(m.r#abstract.as_deref(), Some("A"));
    assert_eq!(m.links.doi.as_deref(), Some("https://doi.org/10.1/x"));
    assert_eq!(m.sources.len(), 2);
}

#[test]
fn urls_keep_ids_readable() {
    assert_eq!(
        url::crossref_doi(RAISSI),
        "https://api.crossref.org/works/10.1016/j.jcp.2018.10.045"
    );
    assert_eq!(
        url::openalex_search("a b", 5, true),
        "https://api.openalex.org/works?filter=title.search:a%20b&per-page=5"
    );
}

/// Fails a number of times, then answers.
struct Flaky {
    fails: u32,
    status: u16,
    tries: AtomicU32,
}

impl Fetch for Flaky {
    fn get<'a>(&'a self, _url: &'a str) -> BoxFuture<'a, Result<Reply, String>> {
        Box::pin(async move {
            let n = self.tries.fetch_add(1, Ordering::SeqCst);
            if n < self.fails {
                if self.status == 0 {
                    return Err("connection refused".into());
                }
                return Ok(Reply {
                    status: self.status,
                    body: vec![],
                });
            }
            Ok(Reply {
                status: 200,
                body: b"{}".to_vec(),
            })
        })
    }
}

fn logged() -> (Arc<Mutex<Vec<NetworkEntry>>>, OnEntry) {
    let seen = Arc::new(Mutex::new(vec![]));
    let into = seen.clone();
    let on: OnEntry = Arc::new(move |e: &NetworkEntry| {
        if let Ok(mut l) = into.lock() {
            l.push(e.clone());
        }
    });
    (seen, on)
}

#[tokio::test(start_paused = true)]
async fn a_failing_source_is_tried_again_then_given_up() {
    let f = Arc::new(Flaky {
        fails: 2,
        status: 503,
        tries: AtomicU32::new(0),
    });
    let (seen, on) = logged();
    let s = Scholar::new(f.clone(), None).on_entry(on);
    assert_eq!(
        s.get(ScholarName::OpenAlex, "https://x/1")
            .await
            .unwrap()
            .as_deref(),
        Some("{}")
    );
    let statuses: Vec<u16> = seen.lock().unwrap().iter().map(|e| e.status).collect();
    assert_eq!(statuses, vec![503, 503, 200]);

    let f = Arc::new(Flaky {
        fails: 9,
        status: 0,
        tries: AtomicU32::new(0),
    });
    let s = Scholar::new(f.clone(), None);
    assert_eq!(
        s.get(ScholarName::OpenAlex, "https://x/2")
            .await
            .unwrap_err(),
        "connection refused"
    );
    assert_eq!(f.tries.load(Ordering::SeqCst), 3);
    assert_eq!(s.log(10).len(), 3);
    // Not found is an answer, not a failure: no retry.
    let f = Arc::new(Flaky {
        fails: 9,
        status: 404,
        tries: AtomicU32::new(0),
    });
    let s = Scholar::new(f.clone(), None);
    assert_eq!(
        s.get(ScholarName::OpenAlex, "https://x/3").await.unwrap(),
        None
    );
    assert_eq!(f.tries.load(Ordering::SeqCst), 1);
}

#[tokio::test(start_paused = true)]
async fn answers_are_cached_and_sources_asked_no_faster_than_they_allow() {
    let dir = tempfile::tempdir().unwrap();
    let r = Arc::new(Recorded::new(replies()));
    let s = Scholar::new(r.clone(), Some(dir.path().join("scholar")));
    let u = url::arxiv_id("2111.12066");
    let t0 = tokio::time::Instant::now();
    assert!(s.get(ScholarName::Arxiv, &u).await.unwrap().is_some());
    assert!(
        s.get(ScholarName::Arxiv, &url::arxiv_id("1706.03762"))
            .await
            .unwrap()
            .is_none()
    );
    assert!(
        t0.elapsed() >= Duration::from_secs(3),
        "arXiv asks for 3 s between requests"
    );
    assert!(s.get(ScholarName::Arxiv, &u).await.unwrap().is_some());
    assert_eq!(r.asked().len(), 2, "the third came from the cache");
    let log = s.log(10);
    assert!(log[0].cached && !log[1].cached, "{log:?}");
    assert_eq!(log[0].url, u);
}

#[tokio::test(start_paused = true)]
async fn wikipedia_gives_the_introduction_of_the_pages_found_in_search_order() {
    let (s, r) = scholar();
    let found = s
        .search(
            "physics informed neural network",
            &[ScholarName::Wikipedia],
            2,
        )
        .await
        .unwrap();
    // The page without an introduction is left out; the first of the search comes first.
    assert_eq!(found.len(), 1, "{found:?}");
    let w = &found[0];
    assert_eq!(w.title, "Physics-informed neural networks");
    assert!(
        w.r#abstract
            .as_deref()
            .unwrap()
            .contains("embed physical laws")
    );
    assert_eq!(
        w.links.page.as_deref(),
        Some("https://en.wikipedia.org/wiki/Physics-informed_neural_networks")
    );
    assert_eq!(w.sources, vec![ScholarName::Wikipedia]);
    assert!(
        r.asked()[0]
            .starts_with(url::wikipedia_search("physics informed neural network", 2).as_str())
    );
}
