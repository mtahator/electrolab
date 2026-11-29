//! Result cache (P1.M1.STO.7, ADR-011).
//!
//! Expensive, deterministic commands (extraction, OCR, page models) are registered with an
//! *implementation version*. Their results are stored under
//! `BLAKE3(command ‖ implementation ‖ canonical JSON input)`. Inputs refer to files by content
//! hash (`BlobRef`), so a changed file is a different key; a new implementation version is a
//! different key too — old entries are simply never asked for again.

use std::fs;
use std::io;
use std::path::PathBuf;

use ep_types::Hash;
use serde_json::Value;

/// Cache key of one call. `serde_json` keeps object keys sorted, so equal inputs serialise
/// identically.
#[must_use]
pub fn cache_key(command: &str, implementation: &str, input: &Value) -> Hash {
    let mut h = blake3::Hasher::new();
    for part in [command.as_bytes(), b"\0", implementation.as_bytes(), b"\0"] {
        h.update(part);
    }
    h.update(input.to_string().as_bytes());
    Hash::from_bytes(*h.finalize().as_bytes())
}

/// Results on disk, one JSON file per key (in the app cache folder: disposable).
#[derive(Debug)]
pub struct ResultCache {
    dir: PathBuf,
}

impl ResultCache {
    /// A cache in `dir` (created if needed).
    ///
    /// # Errors
    /// The folder cannot be created.
    pub fn open(dir: impl Into<PathBuf>) -> io::Result<Self> {
        let dir = dir.into();
        fs::create_dir_all(&dir)?;
        Ok(Self { dir })
    }

    fn path(&self, key: &Hash) -> PathBuf {
        let h = key.to_hex();
        self.dir.join(&h[..2]).join(format!("{h}.json"))
    }

    /// A stored result, if any (unreadable entries count as misses).
    #[must_use]
    pub fn get(&self, key: &Hash) -> Option<Value> {
        let text = fs::read_to_string(self.path(key)).ok()?;
        serde_json::from_str(&text).ok()
    }

    /// Store a result (atomic: temporary file, then rename).
    ///
    /// # Errors
    /// Disk error.
    pub fn put(&self, key: &Hash, value: &Value) -> io::Result<()> {
        let path = self.path(key);
        if let Some(d) = path.parent() {
            fs::create_dir_all(d)?;
        }
        let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
        fs::write(&tmp, value.to_string())?;
        fs::rename(&tmp, &path)
    }

    /// Go through every stored result and remove those `keep` turns down; entries that cannot
    /// be read are removed too (they are misses anyway). Returns how many were removed.
    ///
    /// # Errors
    /// The cache folder cannot be read.
    pub fn retain(&self, mut keep: impl FnMut(&Value) -> bool) -> io::Result<usize> {
        let mut removed = 0;
        for sub in fs::read_dir(&self.dir)?.filter_map(Result::ok) {
            let Ok(files) = fs::read_dir(sub.path()) else {
                continue;
            };
            for f in files.filter_map(Result::ok) {
                let p = f.path();
                if p.extension().is_none_or(|e| e != "json") {
                    continue;
                }
                let value = fs::read_to_string(&p)
                    .ok()
                    .and_then(|t| serde_json::from_str::<Value>(&t).ok());
                if !value.as_ref().is_some_and(&mut keep) && fs::remove_file(&p).is_ok() {
                    removed += 1;
                }
            }
        }
        Ok(removed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn retain_keeps_what_is_wanted_and_drops_broken_entries() {
        let d = tempfile::tempdir().expect("tmp");
        let c = ResultCache::open(d.path()).expect("open");
        let (a, b, broken) = (
            cache_key("x", "1", &json!(1)),
            cache_key("x", "1", &json!(2)),
            cache_key("x", "1", &json!(3)),
        );
        c.put(&a, &json!({ "keep": true })).expect("put");
        c.put(&b, &json!({ "keep": false })).expect("put");
        c.put(&broken, &json!(0)).expect("put");
        fs::write(c.path(&broken), "{ not json").expect("break");
        let removed = c.retain(|v| v["keep"] == json!(true)).expect("retain");
        assert_eq!(removed, 2);
        assert_eq!(c.get(&a), Some(json!({ "keep": true })));
        assert_eq!((c.get(&b), c.get(&broken)), (None, None));
    }

    #[test]
    fn keys_depend_on_everything_that_matters() {
        let a = cache_key("document.extract", "1", &json!({ "b": 1, "a": 2 }));
        assert_eq!(
            a,
            cache_key("document.extract", "1", &json!({ "a": 2, "b": 1 }))
        );
        assert_ne!(
            a,
            cache_key("document.extract", "2", &json!({ "a": 2, "b": 1 }))
        );
        assert_ne!(
            a,
            cache_key("document.render", "1", &json!({ "a": 2, "b": 1 }))
        );
        assert_ne!(
            a,
            cache_key("document.extract", "1", &json!({ "a": 3, "b": 1 }))
        );
    }
}
