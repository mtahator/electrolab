//! `document.*` PDF commands through the bus, on fixture papers (needs `PDFium`:
//! `cargo xtask fetch-natives`; skipped with a note when missing).
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)] // tests and their helpers stop loudly

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

use ep_bus::{Bus, CommandError, Envelope};
use ep_document::{BlobAccess, Document};
use ep_document_contract::{
    DocInfo, Link, LinkTarget, OutlineItem, PageText, Rendered, SearchResult,
};
use ep_types::{BlobRef, Hash, MediaType};
use serde_json::{Value, json};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

/// Every hash maps to one fixture file.
struct OneFile(PathBuf);
impl BlobAccess for OneFile {
    fn path_of(&self, _hash: &Hash) -> Option<PathBuf> {
        Some(self.0.clone())
    }
}

fn setup(file: &Path, cache: &Path) -> Option<(Arc<Bus>, BlobRef)> {
    let dir = root().join(".natives/pdfium/bin");
    if !dir.exists() {
        eprintln!("skipped: PDFium not fetched");
        return None;
    }
    let bus = Arc::new(Bus::default());
    let pdf = ep_document::start_pdfium(&dir).expect("pdfium");
    Document::new(
        Arc::new(OneFile(file.to_path_buf())),
        Some(pdf),
        Some(cache),
    )
    .expect("engine")
    .register(&bus)
    .expect("register");
    let bytes = std::fs::read(file).unwrap();
    Some((
        bus,
        BlobRef {
            hash: Hash::of(&bytes),
            size: bytes.len() as u64,
            media_type: MediaType::pdf(),
        },
    ))
}

async fn call<T: serde::de::DeserializeOwned>(
    bus: &Bus,
    name: &str,
    input: Value,
) -> Result<T, CommandError> {
    Ok(serde_json::from_value(bus.call(Envelope::new(name, input)).await?).expect("contract"))
}

#[tokio::test]
async fn reading_commands_on_the_wikipedia_fixture() {
    let d = tempfile::tempdir().unwrap();
    let file = root().join("fixtures/papers/fawiki-artificial-neural-network.pdf");
    let Some((bus, f)) = setup(&file, d.path()) else {
        return;
    };

    let info: DocInfo = call(&bus, "document.info", json!({ "file": f }))
        .await
        .unwrap();
    assert_eq!(info.pages as usize, info.sizes.len());
    assert!(info.sizes[0].width > 100.0);

    let text: PageText = call(&bus, "document.text", json!({ "file": f, "page": 1 }))
        .await
        .unwrap();
    assert!(text.words.len() > 50);
    assert_eq!(text.boxes.len(), text.text.chars().count());

    let t = Instant::now();
    let r1: Rendered = call(
        &bus,
        "document.render",
        json!({ "file": f, "page": 1, "width_px": 800 }),
    )
    .await
    .unwrap();
    let cold = t.elapsed();
    let t = Instant::now();
    let r2: Rendered = call(
        &bus,
        "document.render",
        json!({ "file": f, "page": 1, "width_px": 800 }),
    )
    .await
    .unwrap();
    let warm = t.elapsed();
    assert_eq!(r1, r2);
    assert_eq!(r1.image.media_type.0.as_str(), "image/png");
    assert!((800..=1600).contains(&r1.width_px), "{}", r1.width_px);
    eprintln!("render 800 px: cold {cold:?}, warm {warm:?}");
    assert!(warm < cold, "second render must come from the cache");

    let thumbs: Vec<Rendered> = call(
        &bus,
        "document.thumbnails",
        json!({ "file": f, "pages": [1, 2], "width_px": 120 }),
    )
    .await
    .unwrap();
    assert_eq!(thumbs.iter().map(|t| t.page).collect::<Vec<_>>(), [1, 2]);

    let links: Vec<Link> = call(&bus, "document.links", json!({ "file": f, "page": 1 }))
        .await
        .unwrap();
    assert!(links.iter().all(|l| !matches!(&l.target, LinkTarget::Url { url } if !(url.starts_with("http") || url.starts_with("mailto:")))));

    let e = call::<PageText>(&bus, "document.text", json!({ "file": f, "page": 99 }))
        .await
        .unwrap_err();
    assert!(matches!(e, CommandError::Failed { ref kind, .. } if kind == "bad_page"));
}

/// The engine with its render cache in `cache` (the daily sweep marked as done, so only the test
/// sweeps).
fn engine(file: &Path, cache: &Path) -> Option<(Arc<Bus>, Arc<Document>, BlobRef)> {
    let dir = root().join(".natives/pdfium/bin");
    if !dir.exists() {
        eprintln!("skipped: PDFium not fetched");
        return None;
    }
    std::fs::create_dir_all(cache).unwrap();
    std::fs::write(cache.join("tidied"), b"").unwrap();
    let bus = Arc::new(Bus::default());
    let doc = Document::new(
        Arc::new(OneFile(file.to_path_buf())),
        Some(ep_document::start_pdfium(&dir).expect("pdfium")),
        Some(cache),
    )
    .expect("engine");
    doc.clone().register(&bus).expect("register");
    let bytes = std::fs::read(file).unwrap();
    let f = BlobRef {
        hash: Hash::of(&bytes),
        size: bytes.len() as u64,
        media_type: MediaType::pdf(),
    };
    Some((bus, doc, f))
}

/// Picture files in the render cache.
fn pictures(cache: &Path) -> Vec<PathBuf> {
    let mut out = vec![];
    let mut stack = vec![cache.join("images")];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() {
                if !p.ends_with("tmp") {
                    stack.push(p);
                }
            } else {
                out.push(p);
            }
        }
    }
    out
}

fn age(path: &Path) {
    let old = std::time::SystemTime::now() - std::time::Duration::from_hours(2);
    std::fs::File::options()
        .write(true)
        .open(path)
        .and_then(|f| f.set_modified(old))
        .unwrap();
}

#[tokio::test]
async fn persian_text_is_read_in_order_and_found() {
    let d = tempfile::tempdir().unwrap();
    let file = root().join("fixtures/papers/fawiki-artificial-neural-network.pdf");
    let Some((bus, f)) = setup(&file, d.path()) else {
        return;
    };
    // PDFium gives most Persian words with their letters reversed and the English inside a
    // Persian line word by word from the right (spike S2, finding 3).
    let text: PageText = call(&bus, "document.text", json!({ "file": f, "page": 1 }))
        .await
        .unwrap();
    let line = "شبکههای عصبی مصنوعی (Artificial Neural Networks - ANN) یا به زبان سادهتر";
    assert!(text.text.contains(line), "{}", text.text);
    let r: SearchResult = call(
        &bus,
        "document.search",
        json!({ "papers": [f.hash], "terms": [{ "text": "مصنوعی" }, { "text": "عصبی مصنوعی" }] }),
    )
    .await
    .unwrap();
    assert!(r.counts.iter().all(|c| c.total > 0), "{:?}", r.counts);
}

#[tokio::test]
async fn a_page_is_kept_in_a_few_sizes_while_zooming() {
    let d = tempfile::tempdir().unwrap();
    let file = root().join("fixtures/papers/fawiki-artificial-neural-network.pdf");
    let Some((bus, _doc, f)) = engine(&file, d.path()) else {
        return;
    };
    let widths: Vec<u32> = (600..=2400).step_by(25).collect();
    for &w in widths.iter().chain(widths.iter().rev()) {
        let r: Rendered = call(
            &bus,
            "document.render",
            json!({ "file": f, "page": 1, "width_px": w }),
        )
        .await
        .unwrap();
        assert!(
            r.width_px >= w && r.width_px <= 2 * w,
            "{} for {w}",
            r.width_px
        );
    }
    // 146 requests; before, every width was a picture of its own.
    let n = pictures(d.path()).len();
    assert!(n <= 8, "{n} pictures of one page");
}

#[tokio::test]
async fn old_and_unused_pictures_are_swept_and_used_ones_stay() {
    let d = tempfile::tempdir().unwrap();
    let file = root().join("fixtures/papers/fawiki-artificial-neural-network.pdf");
    let Some((bus, doc, f)) = engine(&file, d.path()) else {
        return;
    };
    let ask = || {
        call::<Rendered>(
            &bus,
            "document.render",
            json!({ "file": f, "page": 1, "width_px": 700 }),
        )
    };
    let used = ask().await.unwrap();
    // What an older version left: an entry for one width with its picture, and a picture
    // nothing points to.
    let images = ep_blob::BlobStore::open(d.path().join("images")).unwrap();
    let old = images
        .put(&b"old picture"[..], MediaType("image/png".into()))
        .unwrap();
    let orphan = images
        .put(&b"orphan picture"[..], MediaType("image/png".into()))
        .unwrap();
    let index = ep_bus::cache::ResultCache::open(d.path().join("index")).unwrap();
    index
        .put(
            &ep_bus::cache::cache_key("document.render", "older", &json!(1)),
            &json!({ "page": 1, "image": old, "width_px": 700, "height_px": 900 }),
        )
        .unwrap();
    for h in [&used.image.hash, &old.hash, &orphan.hash] {
        age(&images.path_of(h));
    }
    let t = doc.tidy_render_cache().unwrap();
    assert_eq!((t.entries, t.images), (1, 2), "{t:?}");
    assert!(images.stat(&used.image.hash).unwrap().is_some());
    assert!(images.stat(&old.hash).unwrap().is_none());
    assert!(images.stat(&orphan.hash).unwrap().is_none());
    // The page still comes from the cache, the same picture.
    assert_eq!(ask().await.unwrap(), used);
}

#[tokio::test]
async fn outline_and_search_on_a_paper_with_bookmarks() {
    let file = root().join(".fixtures/papers/arxiv-2111.12066v2.pdf");
    if !file.exists() {
        eprintln!("skipped: fixtures not fetched");
        return;
    }
    let d = tempfile::tempdir().unwrap();
    let Some((bus, f)) = setup(&file, d.path()) else {
        return;
    };
    let outline: Vec<OutlineItem> = call(&bus, "document.outline", json!({ "file": f }))
        .await
        .unwrap();
    assert!(outline.len() > 1, "outline: {outline:?}");
    assert!(
        outline
            .iter()
            .any(|o| matches!(o.target, Some(LinkTarget::Page { .. })))
    );

    let t = Instant::now();
    let r: SearchResult = call(
        &bus,
        "document.search",
        json!({ "papers": [f.hash], "terms": [{ "text": "thermal" }] }),
    )
    .await
    .unwrap();
    eprintln!("first search (builds the index): {:?}", t.elapsed());
    assert!(r.counts[0].total > 3);
    let hit = &r.hits[0];
    assert!(!hit.rects.is_empty() && hit.page >= 1);
    let t = Instant::now();
    let _: SearchResult = call(
        &bus,
        "document.search",
        json!({ "papers": [f.hash], "terms": [{ "text": "neural network" }] }),
    )
    .await
    .unwrap();
    eprintln!("second search (index cached): {:?}", t.elapsed());
}
