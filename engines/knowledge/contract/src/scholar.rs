//! References and scholarly sources (KNO.7–8).

use ep_types::{PageRect, PaperId};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// A scholarly source.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum ScholarName {
    /// openalex.org.
    OpenAlex,
    /// semanticscholar.org.
    SemanticScholar,
    /// arxiv.org.
    Arxiv,
    /// crossref.org.
    Crossref,
    /// europepmc.org.
    EuropePmc,
    /// en.wikipedia.org (search only: the introduction of the pages found).
    Wikipedia,
    /// The bibliography entry itself (no network).
    Entry,
}

/// Identifiers of a work.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct WorkIds {
    /// DOI, lowercase, without `https://doi.org/`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub doi: Option<String>,
    /// arXiv identifier without version (`2111.12066`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub arxiv: Option<String>,
    /// OpenAlex id (`W2741809807`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub openalex: Option<String>,
    /// Semantic Scholar paper id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub s2: Option<String>,
    /// PubMed id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pmid: Option<String>,
    /// PubMed Central id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pmcid: Option<String>,
}

/// Where a work can be read.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct WorkLinks {
    /// An open-access PDF.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pdf: Option<String>,
    /// `https://doi.org/…`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub doi: Option<String>,
    /// The work's page at its source.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page: Option<String>,
}

/// A paper as scholarly sources know it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Work {
    /// Identifiers.
    #[serde(default)]
    pub ids: WorkIds,
    /// Title.
    pub title: String,
    /// Authors, as "Given Family" when known.
    #[serde(default)]
    pub authors: Vec<String>,
    /// Journal, conference or repository.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub venue: Option<String>,
    /// Year.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub year: Option<u32>,
    /// Abstract.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub r#abstract: Option<String>,
    /// Links.
    #[serde(default)]
    pub links: WorkLinks,
    /// A free copy is known.
    #[serde(default)]
    pub open_access: bool,
    /// Times cited, when a source says.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cited_by: Option<u32>,
    /// The sources it was put together from.
    #[serde(default)]
    pub sources: Vec<ScholarName>,
}

/// One entry of a paper's reference list (`knowledge.references`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct ReferenceEntry {
    /// 0-based position in the list.
    pub index: u32,
    /// Printed label ("12" for "[12]").
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    /// The entry as printed.
    pub text: String,
    /// 1-based page of the entry.
    pub page: u32,
    /// The entry's box on that page.
    pub rect: PageRect,
    /// What is known of it: from the entry alone, or resolved.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub work: Option<Work>,
    /// The work was looked up in scholarly sources.
    #[serde(default)]
    pub resolved: bool,
    /// The paper is in the library.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub in_library: Option<PaperId>,
}

/// Input of `knowledge.resolve_reference`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ResolveReference {
    /// The citing paper.
    pub paper: PaperId,
    /// 0-based index in its reference list.
    pub index: u32,
    /// Look it up in scholarly sources (needs the network allowed).
    #[serde(default)]
    pub network: bool,
}

/// Input of `knowledge.scholar_search`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ScholarSearch {
    /// Words to look for.
    pub query: String,
    /// Which sources (missing: OpenAlex, then Semantic Scholar).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sources: Option<Vec<ScholarName>>,
    /// Most works (default 10).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<u32>,
}

/// Input of `knowledge.citing` and `knowledge.related`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct WorkRequest {
    /// The work.
    pub work: Work,
    /// Most works (default 10).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<u32>,
}

/// Input of `knowledge.fetch_fulltext`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct FetchFulltext {
    /// The work; its open-access PDF is fetched.
    pub work: Work,
}

/// Output of `knowledge.fetch_fulltext`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Fetched {
    /// The paper added to the library.
    pub paper: PaperId,
}

/// Input of `knowledge.network_log`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct NetworkLogRequest {
    /// Most entries, newest first (default 200).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<u32>,
}

/// One request to the network (event `knowledge.network`, `knowledge.network_log`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct NetworkEntry {
    /// When (Unix ms).
    pub at_ms: i64,
    /// Which source.
    pub source: ScholarName,
    /// What was asked.
    pub url: String,
    /// HTTP status (0: no answer).
    pub status: u16,
    /// How long it took.
    pub ms: u32,
    /// Answered from the cache, without the network.
    pub cached: bool,
}

/// Whether scholarly sources may be asked (`knowledge.network_setting`, `knowledge.set_network`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct NetworkSetting {
    /// The person allows asking scholarly sources (off until they turn it on).
    #[serde(default)]
    pub allowed: bool,
}
