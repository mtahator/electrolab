//! Contract of the Connections engine — typed, explained links between papers.
//!
//! See `engines/connections/CONTRACT.md` and `docs/design/connections-2026-12-16.md`.
#![deny(missing_docs)]

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

pub use ep_types::PaperId;

pub mod pack;
pub mod profile;
pub mod work;

/// Contract version; experimental until a second host uses it (Draft 2.2 §8.3).
pub const VERSION: &str = "0.7.0";

/// Command names.
pub mod commands {
    /// How far the engine is: papers profiled, edges, method nodes, packs.
    pub const STATUS: &str = "connections.status";
    /// Papers and the edges between them.
    pub const GRAPH: &str = "connections.graph";
    /// The strongest edges of one paper.
    pub const RELATED: &str = "connections.related";
    /// One edge with its evidence.
    pub const EDGE: &str = "connections.edge";
    /// The methods a paper uses or names.
    pub const METHODS: &str = "connections.methods";
    /// One method node: its names, relations and papers.
    pub const METHOD: &str = "connections.method";
    /// The installed knowledge packs.
    pub const PACKS: &str = "connections.packs";
    /// Profile one paper (E3) and make the edges again.
    pub const PROFILE_PAPER: &str = "connections.profile_paper";
    /// Profile every paper of the open library (or some), then make the edges again.
    pub const PROFILE_LIBRARY: &str = "connections.profile_library";
    /// Pack pages near a paper's method paragraphs, by meaning (E6).
    pub const PACK_NEAR: &str = "connections.pack_near";
    /// Install a built pack from a folder (E6).
    pub const PACK_INSTALL: &str = "connections.pack_install";
    /// Remove an installed pack (E6).
    pub const PACK_REMOVE: &str = "connections.pack_remove";
    /// Follow the citations at a method mention to its sources (E7, network).
    pub const TRACE: &str = "connections.trace";
    /// The sources read for a paper's mentions (E7).
    pub const SOURCES: &str = "connections.sources";
    /// A method card of a paper section or a pack page, made when needed (E4).
    pub const CARD: &str = "connections.card";
    /// Check an edge and explain it in one sentence (E9).
    pub const EXPLAIN: &str = "connections.explain";
    /// The 3D map of a folder or of papers selected (design §17).
    pub const MAP: &str = "connections.map";
    /// Walk the references and citations of one paper (design §18).
    pub const DISCOVER: &str = "connections.discover";
    /// Walk on from one work of a kept walk and add what is found (design §18.8).
    pub const DISCOVER_MORE: &str = "connections.discover_more";
    /// What the links of a kept walk are about (design §18.8).
    pub const DISCOVER_LINKS: &str = "connections.discover_links";
}

/// Events.
pub mod events {
    /// The edges were made again: `{ edges, papers }`.
    pub const CHANGED: &str = "connections.changed";
    /// Progress of `profile_library`: `{ done, total, paper }`.
    pub const PROFILING: &str = "connections.profiling";
    /// How far a walk of references and citations is: `{ paper, level, read, works }`.
    pub const DISCOVERING: &str = "connections.discovering";
}

/// Error kinds.
pub mod errors {
    /// No edge or node with that id.
    pub const NOT_FOUND: &str = "not_found";
    /// An input out of its range (a limit of 0, a confidence outside 0–1).
    pub const BAD_INPUT: &str = "bad_input";
    /// The engine's tables or the pack folder could not be read or written.
    pub const STORE: &str = "store";
    /// No library is open.
    pub const NO_PROJECT: &str = "no_project";
    /// The paper has no profile yet.
    pub const NO_PROFILE: &str = "no_profile";
    /// No pack with that id, or the folder is no pack.
    pub const NO_PACK: &str = "no_pack";
    /// No chat model to make a card or an explanation.
    pub const NO_MODEL: &str = "no_model";
    /// The network is off (sources are not read).
    pub const NETWORK_OFF: &str = "network_off";
    /// Reading a source failed.
    pub const SOURCE_FAILED: &str = "source_failed";
}

/// The type of a connection (design §10.3), strongest kinds first.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum EdgeKind {
    /// The signatures match, or match after a named reduction.
    SameEquation,
    /// One method node (or equivalent nodes), with different names in the two papers.
    SameMethodOtherNames,
    /// One method node, the same name.
    SameMethod,
    /// One paper's method is a special case or a generalisation of the other's.
    SpecialCase,
    /// One paper's method solves the other paper's problem.
    MethodAppliedToProblem,
    /// The problem fields of the cards match.
    SameProblem,
    /// The cards are close, the fields of use differ, and no stronger type applies.
    CrossFieldAnalogy,
    /// The same dataset, software, benchmark or reference genome.
    SharedData,
    /// The same source behind a method, or one paper cites the other.
    SharedSource,
    /// Only meaning or words.
    Related,
}

/// A candidate finder (design §10.1).
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum Channel {
    /// The same or a close equation signature.
    Equation,
    /// The same method node.
    Method,
    /// Close paragraphs of the same role.
    Meaning,
    /// Close field-neutral method cards.
    Abstract,
    /// Shared rare terms and symbols.
    Words,
    /// The same physical quantities and dimensions.
    Quantities,
    /// The same data and tools.
    Data,
    /// The same sources, or a citation.
    Sources,
}

/// How one method node stands to another (design §7).
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum Relation {
    /// The same method under another name.
    Equivalent,
    /// A special case of the other.
    SpecialCaseOf,
    /// A generalisation of the other.
    GeneralisationOf,
    /// A close method that differs in a named way.
    VariantOf,
    /// Only the meaning is close.
    SameFamily,
}

/// Which side of an edge a piece of evidence is on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Side {
    /// Paper `a`.
    A,
    /// Paper `b`.
    B,
    /// The method node both papers meet at.
    Node,
}

/// Where a quote comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum EvidenceSource {
    /// A paper of the library.
    Paper,
    /// A knowledge pack page.
    Pack,
    /// A source read for a method (a shadow paper).
    Source,
    /// A relation between two methods the engine knows without a pack (design §19.3).
    Known,
}

/// One quote behind an edge.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "ConnectionEvidence")]
pub struct Evidence {
    /// Which side it stands for.
    pub side: Side,
    /// Where the quote comes from.
    pub source: EvidenceSource,
    /// The paper it is in, when it is in one.
    #[serde(default)]
    pub paper: Option<PaperId>,
    /// The page (1-based), when it is in a paper.
    #[serde(default)]
    pub page: Option<u32>,
    /// The words, as they are in the text.
    pub quote: String,
}

/// The score one channel gave an edge.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct ChannelScore {
    /// The channel.
    pub channel: Channel,
    /// Its calibrated score, 0–1.
    pub score: f64,
}

/// One thing two papers share, behind an edge (design §19): a method, an equation, a term of
/// their texts, their closest sections, or their sources.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "ConnectionShared")]
pub struct Shared {
    /// The channel that found it.
    pub channel: Channel,
    /// What it is: the method's name, the equation's name, the term. Empty for the closest
    /// sections (`a` and `b` name them) and for sources.
    pub name: String,
    /// How paper `a` writes it, when that differs from `name` or says more (its own name of a
    /// method, the equation as it gives it, its section).
    #[serde(default)]
    pub a: Option<String>,
    /// How paper `b` writes it.
    #[serde(default)]
    pub b: Option<String>,
    /// For two related methods, or two forms of an equation: how `a`'s stands to `b`'s.
    #[serde(default)]
    pub relation: Option<Relation>,
    /// For an equation: the special cases taken until the two forms are one, in words
    /// ("steady state"); empty when they are the same form.
    #[serde(default)]
    pub steps: Vec<String>,
    /// For sources: one paper cites the other.
    #[serde(default)]
    pub cites: bool,
    /// For sources: how many references both list.
    #[serde(default)]
    pub count: u32,
    /// How much it counts, 0–1.
    pub score: f64,
}

/// A typed connection between two papers.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Edge {
    /// Stable id of the edge.
    pub id: String,
    /// One paper.
    pub a: PaperId,
    /// The other paper.
    pub b: PaperId,
    /// The type.
    pub kind: EdgeKind,
    /// 0–1.
    pub confidence: f64,
    /// What each channel found.
    #[serde(default)]
    pub channels: Vec<ChannelScore>,
    /// The one sentence shown on hover, when it passed its check.
    #[serde(default)]
    pub explanation: Option<String>,
    /// The quotes on both sides.
    #[serde(default)]
    pub evidence: Vec<Evidence>,
    /// What the two papers share, the strongest first (design §19).
    #[serde(default)]
    pub shared: Vec<Shared>,
}

/// `connections.status` input.
#[derive(Clone, Debug, Default, Serialize, Deserialize, JsonSchema)]
pub struct StatusQuery {
    /// Only these papers (all when missing).
    #[serde(default)]
    pub papers: Option<Vec<PaperId>>,
}

/// How far the engine is.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Status {
    /// Papers with a profile.
    pub profiled: usize,
    /// Edges (touching the papers asked about).
    pub edges: usize,
    /// Method nodes in the registry.
    pub nodes: usize,
    /// Installed knowledge packs.
    pub packs: usize,
}

/// `connections.graph` input.
#[derive(Clone, Debug, Default, Serialize, Deserialize, JsonSchema)]
pub struct GraphQuery {
    /// Only edges between these papers (all when missing).
    #[serde(default)]
    pub papers: Option<Vec<PaperId>>,
    /// Only these types (all when missing).
    #[serde(default)]
    pub kinds: Option<Vec<EdgeKind>>,
    /// Leave out edges below this confidence (0–1).
    #[serde(default)]
    pub min_confidence: Option<f64>,
}

/// Papers and the edges between them.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Graph {
    /// Every paper with an edge kept, in id order.
    pub papers: Vec<PaperId>,
    /// The edges, strongest first.
    pub edges: Vec<Edge>,
}

/// `connections.related` input.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
pub struct RelatedQuery {
    /// The paper.
    pub paper: PaperId,
    /// At most this many edges (10 by default, at most 100).
    #[serde(default)]
    pub limit: Option<usize>,
}

/// `connections.edge` input.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
pub struct EdgeQuery {
    /// The edge id.
    pub id: String,
}

/// `connections.methods` input.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
pub struct MethodsQuery {
    /// The paper.
    pub paper: PaperId,
}

/// A method a paper uses or names.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct MethodUse {
    /// The method node.
    pub node: String,
    /// What this paper calls it.
    pub name_here: String,
    /// The page where it is named (1-based).
    pub page: u32,
    /// The words that name it.
    pub quote: String,
}

/// `connections.method` input.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
pub struct MethodQuery {
    /// The node id.
    pub node: String,
}

/// One name of a method.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct NodeName {
    /// The name.
    pub name: String,
    /// The field it is used in.
    #[serde(default)]
    pub field: Option<String>,
    /// Where the name was seen (a paper, a pack page, a source).
    #[serde(default)]
    pub seen_in: Option<String>,
}

/// A relation of one node to another.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct NodeRelation {
    /// How this node stands to `node`.
    pub relation: Relation,
    /// The other node.
    pub node: String,
}

/// One method in the registry.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct MethodNode {
    /// Stable id.
    pub id: String,
    /// The canonical name.
    pub name: String,
    /// All its names.
    #[serde(default)]
    pub names: Vec<NodeName>,
    /// Its relations to other nodes.
    #[serde(default)]
    pub relations: Vec<NodeRelation>,
    /// Papers that use it.
    #[serde(default)]
    pub papers: Vec<PaperId>,
}

/// An installed knowledge pack (design §9).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct PackInfo {
    /// Pack id, as in its manifest.
    pub id: String,
    /// Name shown.
    pub name: String,
    /// Version.
    pub version: String,
    /// Pages.
    pub pages: u64,
    /// Paragraphs.
    pub paragraphs: u64,
    /// Size on disk.
    pub bytes: u64,
}
