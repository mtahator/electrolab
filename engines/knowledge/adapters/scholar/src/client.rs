//! One client for every source: a rate limit per source, a cache with expiry, retries with
//! back-off and jitter, a timeout, and a log of every request.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use ep_knowledge_contract::{NetworkEntry, ScholarName};
use futures::future::BoxFuture;
use tokio::time::Instant;

/// A reply of the network.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reply {
    /// HTTP status.
    pub status: u16,
    /// The body.
    pub body: Vec<u8>,
}

impl Reply {
    /// The body as text.
    #[must_use]
    pub fn text(&self) -> String {
        String::from_utf8_lossy(&self.body).to_string()
    }
}

/// The network (`Http`) or recorded answers (`Recorded`).
pub trait Fetch: Send + Sync {
    /// GET a URL.
    fn get<'a>(&'a self, url: &'a str) -> BoxFuture<'a, Result<Reply, String>>;
}

/// Answers kept in files (tests; CI never calls a live service): every `*.json` in a folder holds
/// `{ "url", "status", "body" }` (`body` a string, or JSON kept as it is). A URL without a file
/// answers 404.
pub struct Recorded {
    replies: HashMap<String, Reply>,
    asked: Mutex<Vec<String>>,
}

impl Recorded {
    /// Answers from the files in `dir`.
    #[must_use]
    pub fn new(dir: impl AsRef<std::path::Path>) -> Self {
        let mut replies = HashMap::new();
        for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let Ok(raw) = std::fs::read_to_string(e.path()) else {
                continue;
            };
            let Ok(v) = serde_json::from_str::<serde_json::Value>(&raw) else {
                continue;
            };
            let Some(url) = v["url"].as_str() else {
                continue;
            };
            let body = match &v["body"] {
                serde_json::Value::String(s) => s.clone(),
                b => b.to_string(),
            };
            let status = u16::try_from(v["status"].as_u64().unwrap_or(200)).unwrap_or(200);
            replies.insert(
                url.to_string(),
                Reply {
                    status,
                    body: body.into_bytes(),
                },
            );
        }
        Self {
            replies,
            asked: Mutex::new(vec![]),
        }
    }

    /// The file name a cache gives a URL's answer.
    #[must_use]
    pub fn file_of(url: &str) -> String {
        format!("{}.json", &blake3::hash(url.as_bytes()).to_hex()[..16])
    }

    /// The URLs asked so far.
    #[must_use]
    pub fn asked(&self) -> Vec<String> {
        self.asked.lock().map(|a| a.clone()).unwrap_or_default()
    }

    /// How many answers it holds.
    #[must_use]
    pub fn len(&self) -> usize {
        self.replies.len()
    }

    /// Whether it holds none.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.replies.is_empty()
    }
}

impl Fetch for Recorded {
    fn get<'a>(&'a self, url: &'a str) -> BoxFuture<'a, Result<Reply, String>> {
        Box::pin(async move {
            if let Ok(mut a) = self.asked.lock() {
                a.push(url.to_string());
            }
            Ok(self.replies.get(url).cloned().unwrap_or(Reply {
                status: 404,
                body: vec![],
            }))
        })
    }
}

/// Fewest milliseconds between two requests to a source (their published limits, kept under).
#[must_use]
pub fn spacing(s: ScholarName) -> u64 {
    match s {
        ScholarName::Arxiv => 3000,
        ScholarName::SemanticScholar => 1100,
        ScholarName::OpenAlex | ScholarName::Crossref | ScholarName::EuropePmc => 120,
        ScholarName::Wikipedia => 200,
        ScholarName::Entry => 0,
    }
}

/// How long a cached answer is used.
pub const CACHE_FOR: Duration = Duration::from_hours(7 * 24);
/// Tries of one request.
pub const TRIES: u32 = 3;
/// Longest wait for one answer.
pub const TIMEOUT: Duration = Duration::from_secs(10);

/// Told of each request.
pub type OnEntry = Arc<dyn Fn(&NetworkEntry) + Send + Sync>;

/// The client.
pub struct Scholar {
    fetch: Arc<dyn Fetch>,
    cache: Option<PathBuf>,
    last: Mutex<HashMap<ScholarName, Instant>>,
    log: Mutex<Vec<NetworkEntry>>,
    on_entry: Option<OnEntry>,
    /// Base wait between tries (tests make it short).
    backoff: Duration,
}

impl Scholar {
    /// A client over `fetch`, caching under `cache` when given.
    #[must_use]
    pub fn new(fetch: Arc<dyn Fetch>, cache: Option<PathBuf>) -> Self {
        Self {
            fetch,
            cache,
            last: Mutex::new(HashMap::new()),
            log: Mutex::new(vec![]),
            on_entry: None,
            backoff: Duration::from_millis(500),
        }
    }

    /// Called with each log entry (the engine publishes them).
    #[must_use]
    pub fn on_entry(mut self, f: OnEntry) -> Self {
        self.on_entry = Some(f);
        self
    }

    /// Base wait between tries.
    #[must_use]
    pub fn backoff(mut self, d: Duration) -> Self {
        self.backoff = d;
        self
    }

    /// The log, newest first.
    #[must_use]
    pub fn log(&self, limit: usize) -> Vec<NetworkEntry> {
        self.log
            .lock()
            .map(|l| l.iter().rev().take(limit).cloned().collect())
            .unwrap_or_default()
    }

    fn write_log(&self, e: NetworkEntry) {
        if let Some(f) = &self.on_entry {
            f(&e);
        }
        if let Ok(mut l) = self.log.lock() {
            l.push(e);
            let n = l.len();
            if n > 2000 {
                l.drain(..n - 2000);
            }
        }
    }

    fn cache_file(&self, url: &str) -> Option<PathBuf> {
        self.cache.as_ref().map(|d| d.join(Recorded::file_of(url)))
    }

    fn cached(&self, url: &str) -> Option<String> {
        let f = self.cache_file(url)?;
        let age = std::fs::metadata(&f)
            .ok()?
            .modified()
            .ok()?
            .elapsed()
            .ok()?;
        if age > CACHE_FOR {
            return None;
        }
        std::fs::read_to_string(f).ok()
    }

    /// GET with the cache, the source's rate limit, retries and the log. `Ok(None)`: not found.
    ///
    /// # Errors
    /// The source failed after every try.
    pub async fn get(&self, source: ScholarName, url: &str) -> Result<Option<String>, String> {
        let at_ms = now_ms();
        if let Some(body) = self.cached(url) {
            self.write_log(NetworkEntry {
                at_ms,
                source,
                url: url.to_string(),
                status: 200,
                ms: 0,
                cached: true,
            });
            return Ok(Some(body));
        }
        let mut last_err = String::new();
        for attempt in 0..TRIES {
            if attempt > 0 {
                let base = self.backoff * 2u32.pow(attempt - 1);
                let jitter = base.mul_f32(fastrand::f32() * 0.5);
                tokio::time::sleep(base + jitter).await;
            }
            self.wait_turn(source).await;
            let t0 = Instant::now();
            let reply = tokio::time::timeout(TIMEOUT, self.fetch.get(url)).await;
            let ms = u32::try_from(t0.elapsed().as_millis()).unwrap_or(u32::MAX);
            let (status, result) = match reply {
                Ok(Ok(r)) => (r.status, Ok(r)),
                Ok(Err(e)) => (0, Err(e)),
                Err(_) => (0, Err("timed out".to_string())),
            };
            self.write_log(NetworkEntry {
                at_ms: now_ms(),
                source,
                url: url.to_string(),
                status,
                ms,
                cached: false,
            });
            match result {
                Ok(r) if (200..300).contains(&r.status) => {
                    if let Some(f) = self.cache_file(url) {
                        if let Some(d) = f.parent() {
                            let _ = std::fs::create_dir_all(d);
                        }
                        let _ = std::fs::write(f, &r.body);
                    }
                    return Ok(Some(r.text()));
                }
                Ok(r) if r.status == 404 || r.status == 400 => return Ok(None),
                Ok(r) => last_err = format!("HTTP {}", r.status),
                Err(e) => last_err = e,
            }
        }
        Err(last_err)
    }

    /// A file (an open-access PDF): rate-limited, tried again and logged, never cached.
    ///
    /// # Errors
    /// It could not be had.
    pub async fn download(&self, source: ScholarName, url: &str) -> Result<Vec<u8>, String> {
        let mut last_err = String::new();
        for attempt in 0..TRIES {
            if attempt > 0 {
                tokio::time::sleep(self.backoff * 2u32.pow(attempt - 1)).await;
            }
            self.wait_turn(source).await;
            let t0 = Instant::now();
            let reply = tokio::time::timeout(TIMEOUT * 6, self.fetch.get(url)).await;
            let ms = u32::try_from(t0.elapsed().as_millis()).unwrap_or(u32::MAX);
            let (status, result) = match reply {
                Ok(Ok(r)) => (r.status, Ok(r)),
                Ok(Err(e)) => (0, Err(e)),
                Err(_) => (0, Err("timed out".to_string())),
            };
            self.write_log(NetworkEntry {
                at_ms: now_ms(),
                source,
                url: url.to_string(),
                status,
                ms,
                cached: false,
            });
            match result {
                Ok(r) if (200..300).contains(&r.status) => return Ok(r.body),
                Ok(r) if (400..500).contains(&r.status) => {
                    return Err(format!("HTTP {}", r.status));
                }
                Ok(r) => last_err = format!("HTTP {}", r.status),
                Err(e) => last_err = e,
            }
        }
        Err(last_err)
    }

    async fn wait_turn(&self, source: ScholarName) {
        let gap = Duration::from_millis(spacing(source));
        let wait = {
            let Ok(mut last) = self.last.lock() else {
                return;
            };
            let now = Instant::now();
            let next = last.get(&source).map_or(now, |t| (*t + gap).max(now));
            last.insert(source, next);
            next - now
        };
        if !wait.is_zero() {
            tokio::time::sleep(wait).await;
        }
    }
}

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
}
