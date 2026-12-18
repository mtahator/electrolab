//! Inputs and outputs of the commands that do work: packs (E6), sources (E7), cards (E4) and
//! explanations (E9). See `engines/connections/CONTRACT.md`.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::PaperId;

/// `connections.pack_near` input.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "NearPagesQuery")]
pub struct PackNearQuery {
    /// The paper.
    pub paper: PaperId,
    /// Pages at most (5 by default, at most 50).
    #[serde(default)]
    pub limit: Option<usize>,
}

/// A pack page near a paper's method paragraph, by meaning only: a candidate, never a decision
/// (design §16.5).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "NearPage")]
pub struct PackNear {
    /// The pack.
    pub pack: String,
    /// The page title.
    pub title: String,
    /// The page's address (for the attribution, CC BY-SA 4.0).
    pub url: String,
    /// The nearest paragraph of the page, word for word.
    pub paragraph: String,
    /// Cosine of the two paragraphs.
    pub score: f32,
    /// The paper's paragraph (`n`).
    pub from: u32,
    /// Its first page.
    pub page: u32,
}

/// `connections.pack_install` input.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "PackInstallRequest")]
pub struct PackInstall {
    /// A folder holding a built pack (`manifest.toml` and its files).
    pub folder: String,
}

/// `connections.pack_remove` input.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "PackRemoveRequest")]
pub struct PackRemove {
    /// The pack's id.
    pub id: String,
}

/// `connections.trace` input.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "TraceMention")]
pub struct TraceRequest {
    /// The paper.
    pub paper: PaperId,
    /// The mention's key or name ("proper orthogonal decomposition").
    pub mention: String,
}

/// `connections.sources` input.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "MethodSourcesQuery")]
pub struct SourcesQuery {
    /// The paper.
    pub paper: PaperId,
}

/// A source read for a method mention (design §8, §16.6).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "MethodSource")]
pub struct SourceRead {
    /// The mention's key.
    pub mention: String,
    /// The reference entry cited at the mention.
    pub entry: u32,
    /// The work's title.
    pub title: String,
    /// Its DOI.
    #[serde(default)]
    pub doi: Option<String>,
    /// Its year.
    #[serde(default)]
    pub year: Option<u32>,
    /// Its abstract.
    #[serde(default)]
    pub r#abstract: Option<String>,
    /// Kept as a source of the method: a name of it is in the title or the abstract, and the
    /// title is the entry's.
    pub kept: bool,
    /// Why it was kept or not.
    pub why: String,
    /// The method's names found in it.
    #[serde(default)]
    pub names: Vec<String>,
}

/// A field of a method card (design §6).
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
#[schemars(rename = "CardFieldName")]
pub enum CardField {
    /// What is solved.
    Problem,
    /// What goes in.
    Input,
    /// What comes out.
    Output,
    /// What is minimised or met.
    Objective,
    /// The key operation.
    Core,
    /// The core equations.
    Equations,
    /// Assumptions.
    Assumptions,
    /// The steps.
    Steps,
    /// Names the text gives the method.
    Names,
    /// Where the text says it is used.
    Uses,
}

/// One line of a card: a short neutral value and its quote, word for word from the section.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "MethodCardLine")]
pub struct CardLine {
    /// The field.
    pub field: CardField,
    /// A short sentence in neutral words.
    pub value: String,
    /// The words of the section it comes from.
    pub quote: String,
    /// Other values given by other sections, kept apart (design §16.3).
    #[serde(default)]
    pub alternatives: Vec<String>,
}

/// What a card is made of.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[schemars(rename = "MethodCardOf")]
pub enum CardOf {
    /// The method paragraphs of a paper (or one of them).
    Paper {
        /// The paper.
        paper: PaperId,
        /// One paragraph (`n`) only.
        #[serde(default)]
        paragraph: Option<u32>,
    },
    /// A pack page's kept sections.
    Page {
        /// The pack.
        pack: String,
        /// The page title.
        title: String,
    },
}

/// `connections.card` input.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "CardQuery")]
pub struct CardRequest {
    /// What to make the card of.
    pub of: CardOf,
    /// Make it again even when kept.
    #[serde(default)]
    pub force: bool,
}

/// A method card.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct MethodCard {
    /// What it is of.
    pub of: CardOf,
    /// Its lines, one per field at most, in field order. Only lines whose quote was found.
    pub lines: Vec<CardLine>,
    /// Lines the model gave whose quote was not in the section (dropped, counted).
    pub dropped: usize,
    /// The model that made it.
    pub model: String,
    /// The prompt version.
    pub prompt: u32,
}

/// `connections.explain` input.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "ExplainEdge")]
pub struct ExplainRequest {
    /// The edge id.
    pub id: String,
    /// Explain again even when kept.
    #[serde(default)]
    pub force: bool,
}

/// `connections.map` input: the papers to draw (all profiled papers when absent).
#[derive(Clone, Debug, Default, Serialize, Deserialize, JsonSchema)]
pub struct MapQuery {
    /// The papers of the folder shown, or the papers selected.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub papers: Option<Vec<PaperId>>,
}

/// One paper on the map (design §17.2).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct MapPaper {
    /// The paper.
    pub paper: PaperId,
    /// Its place in the unit ball.
    pub at: [f32; 3],
    /// Its place on the flat map, in the unit disc: laid out on a plane, not `at` seen from one
    /// side (design §17.5).
    pub flat: [f32; 2],
    /// Its field (index into `fields`), when it belongs to one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub field: Option<usize>,
    /// Whether its place came from what it is about (the words of its title and opening, or
    /// its vectors); else from its connections alone.
    pub placed_by_meaning: bool,
}

/// A field of the map: a cloud of papers about the same thing, named by what they share.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct MapField {
    /// Its name.
    pub name: String,
    /// What gives the name: `method`, `equation`, `title` (words their titles share) or
    /// `terms` (phrases their openings share).
    pub named_by: String,
    /// Its papers (indexes into `papers`).
    pub papers: Vec<usize>,
    /// Its centre.
    pub centre: [f32; 3],
    /// Its radius.
    pub radius: f32,
}

/// What a mark on the map stands for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum MarkKind {
    /// A method node shared by papers of the map.
    Method,
    /// An equation family given by papers of the map.
    Equation,
}

/// Where a paper names a method or gives an equation.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct MarkUse {
    /// The paper (index into `papers`).
    pub paper: usize,
    /// The name or the equation as the paper writes it.
    pub as_written: String,
    /// Its page.
    pub page: u32,
    /// The sentence.
    pub quote: String,
}

/// A method or an equation that papers of the map share.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct MapMark {
    /// Method or equation.
    pub kind: MarkKind,
    /// The method node id, or the equation family.
    pub id: String,
    /// Its name.
    pub name: String,
    /// All its names (for a method, across fields).
    pub names: Vec<String>,
    /// Where each paper uses it.
    pub uses: Vec<MarkUse>,
    /// Its place.
    pub at: [f32; 3],
}

/// The map of a folder or of papers selected (design §17).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct LibraryMap {
    /// The papers, profiled ones only.
    pub papers: Vec<MapPaper>,
    /// The edges between them, strongest first.
    pub edges: Vec<crate::Edge>,
    /// The fields (clouds).
    pub fields: Vec<MapField>,
    /// Shared methods and equations.
    pub marks: Vec<MapMark>,
    /// Papers asked for that are not profiled yet.
    pub not_profiled: Vec<PaperId>,
}

/// Walk outward from one paper through its references and the works citing it (design §18).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct DiscoverRequest {
    /// The paper to start from.
    pub paper: PaperId,
    /// How many levels: 1 to 3.
    pub levels: u8,
    /// How many references and how many citing works are taken from each work: 5 to 20.
    pub per_work: u32,
    /// Walk anew instead of reading the walk kept.
    #[serde(default)]
    pub again: bool,
    /// Ask nothing: the newest walk kept for the paper, whatever its choices, else `not_found`.
    #[serde(default)]
    pub kept_only: bool,
}

/// Walk on from one work of a kept walk and add what is found to it (design §18.8).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct DiscoverMore {
    /// The paper the kept walk started from.
    pub paper: PaperId,
    /// The kept walk's levels.
    pub levels: u8,
    /// The kept walk's works per work.
    pub per_work: u32,
    /// The work to walk on from (an index into the kept walk's `works`).
    pub from: usize,
    /// How many levels to walk from it: 1 to 3.
    pub more_levels: u8,
    /// How many references and citing works to take from each work: 5 to 20.
    pub more_per_work: u32,
}

/// Which kept walk to tell the links of (design §18.8).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct DiscoverLinksQuery {
    /// The paper the kept walk started from.
    pub paper: PaperId,
    /// The kept walk's levels.
    pub levels: u8,
    /// The kept walk's works per work.
    pub per_work: u32,
}

/// What kind of thing a link of a walk is about (design §19.5).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum TopicKind {
    /// A method both works name (or two methods that are related).
    Method,
    /// An equation both works name.
    Equation,
    /// A phrase of their titles and abstracts.
    Phrase,
}

/// What one link of a walk is about.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct LinkTopic {
    /// One work (an index into `works`); for a citation, the citing one.
    pub a: usize,
    /// The other; for a citation, the cited one.
    pub b: usize,
    /// One cites the other (else they are linked by meaning).
    pub cites: bool,
    /// What both works are about: a method or an equation both name, else the phrase both use
    /// and few others of the walk do; none when they share none.
    pub topic: Option<String>,
    /// What kind of thing the topic is.
    #[serde(default)]
    pub kind: Option<TopicKind>,
    /// How work `a` names it, when the two name it differently or name related methods.
    #[serde(default)]
    pub a_name: Option<String>,
    /// How work `b` names it.
    #[serde(default)]
    pub b_name: Option<String>,
    /// For two related methods: how `a`'s stands to `b`'s.
    #[serde(default)]
    pub relation: Option<crate::Relation>,
    /// Works of the walk both cite.
    #[serde(default)]
    pub shared_refs: u32,
}

/// A topic and how many links of the walk are about it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct TopicCount {
    /// The topic, as written.
    pub name: String,
    /// Links about it.
    pub links: usize,
    /// What kind of thing it is.
    #[serde(default)]
    pub kind: Option<TopicKind>,
}

/// What the links of a walk are about (design §18.8).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct LinkTopics {
    /// Every link of the walk, citations and links of meaning.
    pub links: Vec<LinkTopic>,
    /// The topics, the most links first.
    pub topics: Vec<TopicCount>,
}

/// How a work was reached from the one before it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Reached {
    /// The paper itself.
    Start,
    /// The work before it cites this one (a reference).
    Reference,
    /// This one cites the work before it.
    Citing,
}

/// What kind of work it is (design §18.7), from its title and abstract.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum WorkKind {
    /// Numerical or computational.
    Simulation,
    /// Laboratory, measurements, wind tunnel.
    Experimental,
    /// Analytical, proofs, models on paper.
    Theoretical,
    /// Survey or overview.
    Review,
    /// Observational, field data, inventories.
    Field,
    /// Datasets, software, tools.
    Data,
    /// None of these is clear.
    #[default]
    Other,
}

/// One work of a walk.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct DiscoveredWork {
    /// What the scholarly sources know of it.
    pub work: ep_knowledge_contract::Work,
    /// 0 for the paper, then 1 to 3.
    pub level: u8,
    /// How it was first reached.
    pub reached: Reached,
    /// The work it was first reached from (an index into `works`).
    pub via: Option<usize>,
    /// Place in the unit ball.
    pub at: [f32; 3],
    /// Place on the flat view, in the unit disc (all zero in a walk kept before it was given).
    #[serde(default)]
    pub flat: [f32; 2],
    /// Its cluster (an index into `clusters`).
    pub cluster: Option<usize>,
    /// The library's paper it is, when it is in the library.
    pub in_library: Option<PaperId>,
    /// Whether its meaning was embedded (else it is placed by its links alone).
    pub embedded: bool,
    /// What kind of work it is.
    pub kind: WorkKind,
    /// How alike it is to the paper (0–1; 1 for the paper).
    pub similarity: f32,
    /// The phrases of its title and abstract that other works of the walk use too, the most
    /// telling first (at most 6): the methods and topics to filter the walk by (design §18.8).
    #[serde(default)]
    pub phrases: Vec<String>,
    /// More was walked from it (`connections.discover_more`).
    #[serde(default)]
    pub expanded: bool,
}

/// Two kept works near in meaning and in shared neighbours.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct NearLink {
    /// One work (an index into `works`).
    pub a: usize,
    /// The other.
    pub b: usize,
    /// How alike they are (0–1).
    pub similarity: f32,
}

/// One work citing another, within a walk.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct CiteLink {
    /// The citing work (an index into `works`).
    pub from: usize,
    /// The cited work.
    pub to: usize,
}

/// A group of works close in meaning and in citations.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct DiscoverCluster {
    /// Its name: the phrase its works share in titles and abstracts, else the words its titles
    /// share; empty when they share none.
    pub name: String,
    /// Its works (indexes into `works`).
    pub works: Vec<usize>,
    /// Its centre.
    pub centre: [f32; 3],
    /// How far its works reach from the centre.
    pub radius: f32,
}

/// A walk of references and citations, laid out in 3D.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Discovery {
    /// The paper it started from.
    pub paper: PaperId,
    /// Levels walked.
    pub levels: u8,
    /// References and citing works taken from each work.
    pub per_work: u32,
    /// The works kept; the first is the paper itself.
    pub works: Vec<DiscoveredWork>,
    /// Who cites whom, among the works kept.
    pub links: Vec<CiteLink>,
    /// The works kept, each linked to its nearest (what is drawn).
    pub near: Vec<NearLink>,
    /// How many works were read before the most meaningful were kept.
    pub pool: usize,
    /// How many of the paper's own bibliography entries were read.
    pub bibliography: usize,
    /// Groups of works.
    pub clusters: Vec<DiscoverCluster>,
    /// When it was walked (milliseconds since 1970).
    pub made_ms: i64,
    /// Whether the walk stopped at its limit of works.
    pub capped: bool,
}
