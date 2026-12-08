//! Digests kept with the papers (made by the Knowledge engine; this engine only keeps them).

use ep_types::PaperId;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// Largest digest kept (bytes of JSON).
pub const MAX_DIGEST: usize = 4 << 20;

/// A digest of a paper. Output of `workspace.get_digests`, input of `workspace.save_digest`
/// (and, for what was seen in its figures, of `get_figures` and `save_figures`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct PaperDigest {
    /// The paper.
    pub paper: PaperId,
    /// The digest, as the engine that made it wrote it.
    pub data: serde_json::Value,
}

/// Input of `workspace.get_digests` and `workspace.get_figures`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct GetDigests {
    /// Which papers; all of the library when missing.
    #[serde(default)]
    pub papers: Option<Vec<PaperId>>,
}

/// A chat with papers, kept as `chats/<id>.json`. Input of `workspace.save_chat`, output of
/// `workspace.get_chats`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct KeptChat {
    /// Letters, digits and `-`.
    pub id: String,
    /// The papers it is about.
    pub papers: Vec<PaperId>,
    /// The chat, as the engine that made it wrote it.
    pub data: serde_json::Value,
}

/// Input of `workspace.get_chats`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct GetChats {
    /// Only these.
    #[serde(default)]
    pub ids: Option<Vec<String>>,
    /// Only those about this paper.
    #[serde(default)]
    pub paper: Option<PaperId>,
}

/// Input of `workspace.remove_chat`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ChatId {
    /// The chat.
    pub id: String,
}
