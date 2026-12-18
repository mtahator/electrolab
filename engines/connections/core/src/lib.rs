//! Core of the Connections engine (design `docs/design/connections-2026-12-16.md`): pure logic,
//! no I/O.
//!
//! - [`ports`]: what the engine needs from outside (its tables, the pack shelf).
//! - [`fake`]: in-memory fakes of every port, made before the real adapters.
//! - [`conformance`]: the promises every implementation of a port keeps, run against the fakes
//!   here and against the real adapters in their own crates.
//! - [`graph`]: the queries over edges (strongest first, a paper's related edges, filters).
//! - [`pack`]: cutting a page into what a knowledge pack keeps.
//! - [`signature`]: equation signatures (normal form, class, family, reductions, comparison).
//! - [`names`]: method names and their keys.
//! - [`profile`]: a paper's profile: paragraphs, equations, method mentions, terms, sources (E3).
//! - [`card`]: method cards, section by section: prompt, quote check, reduce (E4).
//! - [`registry`]: method nodes, their names and relations (E5).
//! - [`seed`]: the names and relations known without a pack.
//! - [`ladder`]: which sources a mention has, and whether one read is kept (E7).
//! - [`fuse`]: channels, fusion and edge types (E8).
//! - [`explain`]: checking and explaining an edge (E9).
#![deny(missing_docs)]

pub mod card;
pub mod conformance;
pub mod discover;
pub mod explain;
pub mod fake;
pub mod fuse;
pub mod graph;
pub mod ladder;
pub mod map;
pub mod names;
pub mod pack;
pub mod ports;
pub mod profile;
pub mod registry;
pub mod seed;
pub mod signature;
