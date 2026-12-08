//! Chatting with papers (KNO.5–6).

use ep_types::{PageQuad, PaperId};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::{Scope, Stream};

/// Input of `knowledge.paper_chat`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ChatRequest {
    /// The chat; a new one when missing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chat: Option<String>,
    /// The papers of a new chat (missing: the whole library). Ignored for an existing chat.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scope: Option<Scope>,
    /// The question.
    pub question: String,
    /// The person allows asking trusted outside sources when the papers cannot answer.
    #[serde(default)]
    pub outside: bool,
    /// The person turned Web on: the web is asked beside the papers (only when the network is
    /// allowed).
    #[serde(default)]
    pub web: bool,
    /// Send what is there while it is made (`knowledge.chatting`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stream: Option<Stream>,
}

/// How well an answer stands on the papers.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum TurnStatus {
    /// Every sentence stands on a cited passage.
    Supported,
    /// Some of it was taken out (a number not in the cited passages).
    Partly,
    /// It cites nothing it was shown.
    #[default]
    Unsupported,
    /// The papers do not say.
    CannotAnswer,
    /// Answered from outside sources, with a label.
    Outside,
    /// Stopped by the person.
    Stopped,
}

/// A passage an answer stands on.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Cite {
    /// The number the answer uses (`[n]`).
    pub n: u32,
    /// The passage id, when it is one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub passage: Option<String>,
    /// The paper.
    pub paper: PaperId,
    /// Its page.
    pub page: u32,
    /// Its lines on the page.
    pub quads: Vec<PageQuad>,
    /// Its words, as printed.
    pub quote: String,
    /// The numbers the answer takes from it stand in it.
    pub numbers_ok: bool,
}

/// A tool the model used.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Tool {
    /// Exact words and symbols in the papers (`document.search`).
    FindInPaper,
    /// Passages by meaning (`knowledge.search`).
    Search,
}

/// One tool step of an answer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Step {
    /// Which.
    pub tool: Tool,
    /// What it was given.
    pub input: String,
    /// What it found.
    pub hits: u32,
}

/// A line of an outside answer and where it comes from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct OutsideSource {
    /// The work's title.
    pub title: String,
    /// Where to read it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    /// The scholarly source.
    pub source: String,
}

/// A web text an answer stands on (`[n]` naming it).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct WebSource {
    /// The number the answer uses (`[n]`).
    pub n: u32,
    /// The page or work's title.
    pub title: String,
    /// Where to read it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    /// The source's short name (`Wikipedia`, `OpenAlex`, `Semantic Scholar`).
    pub source: String,
    /// The first words of the text read (at most 300 characters).
    pub quote: String,
}

/// A question and its answer.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct ChatTurn {
    /// The question.
    pub question: String,
    /// The answer, with `[n]` where it stands on cite `n`.
    pub answer: String,
    /// How well it stands.
    pub status: TurnStatus,
    /// What it stands on.
    pub cites: Vec<Cite>,
    /// Tools the model used.
    pub steps: Vec<Step>,
    /// Outside sources, for `outside`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub outside: Vec<OutsideSource>,
    /// Web texts the answer cites.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub web: Vec<WebSource>,
    /// Paragraphs and list items of the answer that cite nothing.
    #[serde(default)]
    pub uncited: u32,
    /// The model.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    /// Time taken.
    pub total_ms: i64,
    /// When it was asked (ms since 1970).
    pub asked_ms: i64,
}

/// A chat with papers.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Chat {
    /// Letters, digits and `-`.
    pub id: String,
    /// From the first question; can be renamed.
    pub title: String,
    /// The papers it is about.
    pub scope: Scope,
    /// Questions and answers, oldest first.
    pub turns: Vec<ChatTurn>,
    /// Made.
    pub created_ms: i64,
    /// Last asked.
    pub updated_ms: i64,
}

/// A chat in a list.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct ChatInfo {
    /// The chat.
    pub id: String,
    /// Its title.
    pub title: String,
    /// Its papers.
    pub scope: Scope,
    /// How many questions.
    pub turns: u32,
    /// Last asked.
    pub updated_ms: i64,
}

/// Input of `knowledge.chat` and `knowledge.remove_chat`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ChatRef {
    /// The chat.
    pub id: String,
}

/// Input of `knowledge.rename_chat`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct RenameChat {
    /// The chat.
    pub id: String,
    /// Its new title.
    pub title: String,
}

/// Where an answer is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ChatStep {
    /// The papers are searched.
    Searching,
    /// The model looks for words.
    Finding,
    /// The web is searched.
    Web,
    /// The answer is written.
    Answering,
    /// It is checked against the passages.
    Checking,
    /// Done.
    Done,
}

/// Event `knowledge.chatting`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Chatting {
    /// The stream id.
    pub id: String,
    /// The chat.
    pub chat: String,
    /// Where it is.
    pub step: ChatStep,
    /// The answer so far.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    /// The finished turn (with `done`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub turn: Option<ChatTurn>,
}
