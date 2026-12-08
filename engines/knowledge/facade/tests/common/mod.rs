//! A library with real documents on a bus, shared by the Knowledge tests.

#![allow(dead_code, clippy::expect_used, clippy::unwrap_used, clippy::panic)]

use std::path::{Path, PathBuf};
use std::sync::Arc;

use ep_bus::{Bus, CommandError, Envelope};
use ep_document::{BlobAccess, Document};
use ep_inference::Inference;
use ep_knowledge::Knowledge;
use ep_types::{BlobRef, Hash, MediaType};
use ep_workspace::Workspace;
use serde_json::{Value, json};

pub const MANUAL: &str = "fixtures/documents/product-manual.pdf";
pub const REPORT: &str = "fixtures/documents/report-business.pdf";

pub fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

pub struct Blobs(Arc<Workspace>);
impl BlobAccess for Blobs {
    fn path_of(&self, hash: &Hash) -> Option<PathBuf> {
        self.0.blob_path(hash)
    }
    fn put(&self, bytes: &[u8], media_type: MediaType) -> std::io::Result<BlobRef> {
        self.0.store_blob(bytes, media_type)
    }
}

pub struct Lib {
    pub bus: Arc<Bus>,
    pub ids: Vec<String>,
    pub dir: Arc<tempfile::TempDir>,
    pub ws: Arc<Workspace>,
    pub knowledge: Arc<Knowledge>,
}

static PDF: std::sync::OnceLock<Arc<dyn ep_document::Backend>> = std::sync::OnceLock::new();

/// A library with these fixtures; `None` when `PDFium` is missing.
pub async fn lib(files: &[&str], inference: Arc<Inference>) -> Option<Lib> {
    let natives = root().join(".natives/pdfium/bin");
    if !natives.exists() || files.iter().any(|f| !root().join(f).exists()) {
        eprintln!("skipped: PDFium or a fixture is missing");
        return None;
    }
    PDF.get_or_init(|| ep_document::start_pdfium(&natives).unwrap());
    let dir = Arc::new(tempfile::tempdir().unwrap());
    let ws = Workspace::new(Arc::new(ep_os::RootDirs(dir.path().join("data"))));
    let mut l = engines(dir, ws, &inference, "cache");
    l.ok("workspace.open_default_library", Value::Null).await;
    for f in files {
        let v = l
            .ok("workspace.add_file", json!({ "path": root().join(f) }))
            .await;
        l.ids.push(v["paper"]["id"].as_str().unwrap().to_string());
    }
    Some(l)
}

/// The engines on a library.
fn engines(
    dir: Arc<tempfile::TempDir>,
    ws: Arc<Workspace>,
    inference: &Arc<Inference>,
    cache: &str,
) -> Lib {
    let bus = Arc::new(Bus::default());
    ws.register(&bus).unwrap();
    let pdf = PDF.get().unwrap().clone();
    Document::new(
        Arc::new(Blobs(ws.clone())),
        Some(pdf),
        Some(&dir.path().join(cache)),
    )
    .unwrap()
    .register(&bus)
    .unwrap();
    inference.register(&bus).unwrap();
    let knowledge = Knowledge::new();
    knowledge.register(&bus).unwrap();
    Lib {
        bus,
        ids: vec![],
        dir,
        ws,
        knowledge,
    }
}

impl Lib {
    /// The same library, opened again by new engines.
    pub fn again(&self, inference: &Arc<Inference>) -> Lib {
        let mut l = engines(self.dir.clone(), self.ws.clone(), inference, "cache-2");
        l.ids.clone_from(&self.ids);
        l
    }
    pub async fn call(&self, c: &str, i: Value) -> Result<Value, CommandError> {
        self.bus.call(Envelope::new(c, i)).await
    }
    pub async fn ok(&self, c: &str, i: Value) -> Value {
        self.call(c, i)
            .await
            .unwrap_or_else(|e| panic!("{c}: {e:?}"))
    }
}

/// Inference with no model: every answer fails as when none is installed.
pub fn no_model() -> Arc<Inference> {
    Inference::with_backend(Arc::new(ep_inference::Replay::new()))
}
