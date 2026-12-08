//! Passages, the index and locating quotes (KNO.2–4).

use ep_types::{PageQuad, PaperId};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::Role;

/// Version of the cutting into passages; passages of an older one are made again.
pub const CHUNKER: u32 = 1;

/// What a passage mostly does.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(rename = "PassageKind")]
pub enum PassageKind {
    /// A sentence of it defines something.
    Definition,
    /// In a method or data section.
    Method,
    /// In a results section, or it reports a measured number.
    Result,
    /// Anything else.
    #[default]
    Text,
}

/// A few sentences of a paper with their place on the page.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Passage {
    /// `<paper>/<n>`.
    pub id: String,
    /// The paper.
    pub paper: PaperId,
    /// 0-based, in reading order.
    pub n: u32,
    /// Index of the section (as in the digest, `s<n>`).
    pub section: String,
    /// The section's heading.
    pub section_title: String,
    /// The section's role.
    pub role: Role,
    /// What it mostly does.
    pub kind: PassageKind,
    /// First and last page.
    pub pages: [u32; 2],
    /// Its text, word for word (white space made one).
    pub text: String,
    /// Its lines on the page, in reading order.
    pub quads: Vec<PageQuad>,
}

/// What is indexed of a paper.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct IndexInfo {
    /// The paper.
    pub paper: PaperId,
    /// Passages indexed.
    pub passages: u32,
    /// Passages with a vector.
    pub vectors: u32,
    /// Version of the cutting.
    pub chunker: u32,
    /// The embedding model, when there are vectors.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub embedder: Option<String>,
    /// When it was made (ms since 1970).
    pub made_ms: i64,
}

/// Input of `knowledge.index_paper`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct IndexRequest {
    /// The paper.
    pub paper: PaperId,
    /// Make it again even when it is there.
    #[serde(default)]
    pub force: bool,
}

/// Input of `knowledge.passages`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct PaperRequest {
    /// The paper.
    pub paper: PaperId,
}

/// Which papers: some, a folder (with the folders in it), or (missing) the whole library.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "PaperScope")]
pub struct Scope {
    /// These papers.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub papers: Option<Vec<PaperId>>,
    /// The papers of this folder.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub collection: Option<String>,
}

/// Input of `knowledge.search`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "PassageSearch")]
pub struct PassageSearch {
    /// Words or a question.
    pub query: String,
    /// Where.
    #[serde(default)]
    pub scope: Scope,
    /// How many (10; at most 50).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<u32>,
    /// Only these kinds (all when empty).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub kinds: Vec<PassageKind>,
}

/// A passage found.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct PassageHit {
    /// The passage.
    pub passage: Passage,
    /// 0–1.
    pub score: f32,
    /// 1-based rank by words.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text_rank: Option<u32>,
    /// 1-based rank by meaning.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vector_rank: Option<u32>,
    /// Words of the query it holds.
    pub terms: Vec<String>,
}

/// Output of `knowledge.search`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "PassageResults")]
pub struct PassageResults {
    /// Best first.
    pub hits: Vec<PassageHit>,
    /// Time of the word search, µs.
    pub text_us: u64,
    /// Time of the meaning search, µs.
    pub vector_us: u64,
    /// Whether meaning was searched (an embedding model is there).
    pub used_vectors: bool,
}

/// Input of `knowledge.locate`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct LocateRequest {
    /// The paper.
    pub paper: PaperId,
    /// Words of the paper.
    pub quote: String,
    /// Where to look first.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page: Option<u32>,
}

/// Where a quote stands.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Located {
    /// First page.
    pub page: u32,
    /// Its lines, in reading order.
    pub quads: Vec<PageQuad>,
    /// Every word of the quote, in order and together.
    pub exact: bool,
    /// Share of the quote's words found (1 when exact).
    pub score: f32,
    /// The text as printed.
    pub matched: String,
}

/// Input of `knowledge.chats` and others that take an optional scope.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ScopeRequest {
    /// Only chats about these papers.
    #[serde(default)]
    pub scope: Option<Scope>,
}
