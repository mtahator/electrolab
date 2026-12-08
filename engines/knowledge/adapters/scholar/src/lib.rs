//! `ScholarSource` adapters (P1.M6.KNO.7): OpenAlex, Semantic Scholar, arXiv, Crossref and
//! Europe PMC, read into one `Work`, over one client with rate limits, a cache, retries and a log.
//! Tests answer from recorded replies (`Recorded`); only `Http` uses the network.

mod client;
mod http;
pub mod parse;
mod sources;

pub use client::{CACHE_FOR, Fetch, OnEntry, Recorded, Reply, Scholar, TIMEOUT, TRIES, spacing};
pub use http::{CLIENT_NAME, Http};
pub use sources::{Lookup, base, url};

/// Runs of white space made one space, trimmed.
#[must_use]
pub fn squash(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}
