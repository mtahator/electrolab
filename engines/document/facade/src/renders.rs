//! The render cache: a few sizes of each page picture (rules in `ep_document_core::sizes`), and
//! a sweep that removes pictures nothing points to any more.
//!
//! Cache entry of one page (file, page, colours, with or without annotations):
//! `{ "sizes": [Rendered, …] }`. Before 2026-11-29 there was one entry and one picture for every
//! width asked; the sweep removes those entries and, with them, their pictures.

use std::collections::HashSet;
use std::io;
use std::path::Path;
use std::sync::Weak;
use std::time::{Duration, SystemTime};

use ep_blob::BlobStore;
use ep_bus::cache::ResultCache;
use ep_document_contract::Rendered;
use ep_types::Hash;
use serde_json::{Value, json};

use crate::Document;

/// The sweep runs at most this often (at start-up).
const EVERY: Duration = Duration::from_hours(24);
/// A picture written this recently may be shown or not yet recorded: never removed.
const SETTLE: Duration = Duration::from_hours(1);
/// File in the render cache folder whose time says when the sweep last ran.
const MARK: &str = "tidied";

/// What a sweep removed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Tidied {
    /// Cache entries.
    pub entries: usize,
    /// Pictures.
    pub images: usize,
    /// Bytes of those pictures.
    pub bytes: u64,
}

/// The kept sizes of one page.
pub(crate) fn kept(v: Option<Value>) -> Vec<Rendered> {
    v.and_then(|v| serde_json::from_value(v["sizes"].clone()).ok())
        .unwrap_or_default()
}

/// The entry for these sizes.
pub(crate) fn entry(sizes: &[Rendered]) -> Value {
    json!({ "sizes": sizes })
}

/// An entry of the old cache: one `Rendered` for one width asked.
fn is_old_render(v: &Value) -> bool {
    v.as_object().is_some_and(|o| {
        o.len() == 4
            && ["page", "image", "width_px", "height_px"]
                .iter()
                .all(|k| o.contains_key(*k))
    })
}

/// Every hash named in a cached result (pictures of pages and objects).
fn hashes(v: &Value, out: &mut HashSet<Hash>) {
    match v {
        Value::Object(o) => {
            for (k, x) in o {
                match x.as_str().and_then(|s| s.parse::<Hash>().ok()) {
                    Some(h) if k == "hash" => {
                        out.insert(h);
                    }
                    _ => hashes(x, out),
                }
            }
        }
        Value::Array(a) => a.iter().for_each(|x| hashes(x, out)),
        _ => {}
    }
}

/// Remove old-style entries, then every picture older than `before` that no entry names.
///
/// # Errors
/// A cache folder cannot be read.
pub(crate) fn tidy(
    images: &BlobStore,
    index: &ResultCache,
    before: SystemTime,
) -> io::Result<Tidied> {
    let mut used = HashSet::new();
    let entries = index.retain(|v| {
        if is_old_render(v) {
            return false;
        }
        hashes(v, &mut used);
        true
    })?;
    let (images, bytes) = images
        .remove_unwanted(before, |h| used.contains(h))
        .map_err(io::Error::other)?;
    Ok(Tidied {
        entries,
        images,
        bytes,
    })
}

impl Document {
    /// Remove cache entries and pictures nothing uses any more (pictures written in the last
    /// hour are kept: they may be on the screen). Hosts need not call it: the engine does it
    /// in the background at start, once a day.
    ///
    /// # Errors
    /// The render cache cannot be read; no render cache configured.
    pub fn tidy_render_cache(&self) -> io::Result<Tidied> {
        let (images, index) = self
            .renders
            .as_ref()
            .ok_or_else(|| io::Error::other("no render cache configured"))?;
        tidy(images, index, SystemTime::now() - SETTLE)
    }

    /// Start the daily sweep of the render cache in `dir`, if it is due.
    pub(crate) fn tidy_in_background(me: Weak<Self>, dir: &Path) {
        let mark = dir.join(MARK);
        let due = std::fs::metadata(&mark)
            .and_then(|m| m.modified())
            .map_or(true, |t| t.elapsed().map_or(true, |e| e >= EVERY));
        if !due {
            return;
        }
        let spawned = std::thread::Builder::new()
            .name("render-cache-tidy".into())
            .spawn(move || {
                let Some(me) = me.upgrade() else { return };
                match me.tidy_render_cache() {
                    Ok(t) => {
                        let _ = std::fs::write(&mark, b"");
                        tracing::info!(
                            entries = t.entries,
                            images = t.images,
                            bytes = t.bytes,
                            "render cache tidied"
                        );
                    }
                    Err(e) => tracing::warn!(error = %e, "render cache could not be tidied"),
                }
            });
        if let Err(e) = spawned {
            tracing::warn!(error = %e, "render cache sweep not started");
        }
    }
}
