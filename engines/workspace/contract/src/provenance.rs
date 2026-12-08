//! Provenance (P1.M6.PRV.1–2): what AI said and what changed about the papers, kept in the
//! library's folder (`provenance/<id>.json`) so the person can read, correct and delete it.

use ep_types::PaperId;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// What an entry is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ProvenanceKind {
    /// A question the person asked.
    Question,
    /// An answer of a chat.
    Answer,
    /// An explanation of a selection, a formula, a figure or a table.
    Explanation,
    /// A summary of a paper.
    Summary,
    /// Annotations were added, changed or removed.
    Annotation,
}

/// A place an output stands on.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct SourceRef {
    /// The paper (missing for an outside source).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub paper: Option<PaperId>,
    /// Its page (0 for an outside source).
    #[serde(default)]
    pub page: u32,
    /// The words it stands on, or an outside work's title.
    pub quote: String,
}

/// One AI output or annotation change. Input of `workspace.add_provenance`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Provenance {
    /// Letters, digits and `-`.
    pub id: String,
    /// The paper it is about.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub paper: Option<PaperId>,
    /// What it is.
    pub kind: ProvenanceKind,
    /// When.
    pub at_ms: i64,
    /// What was said or changed (at most 20 000 characters).
    pub text: String,
    /// The model that made it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    /// The prompts and checks used (`task@version`).
    #[serde(default)]
    pub assets: Vec<String>,
    /// What it stands on.
    #[serde(default)]
    pub sources: Vec<SourceRef>,
    /// The person's correction, kept beside the original.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub edited: Option<String>,
}

/// Input of `workspace.provenance`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct GetProvenance {
    /// Only about this paper.
    #[serde(default)]
    pub paper: Option<PaperId>,
    /// At most this many (newest first; 500 when missing).
    #[serde(default)]
    pub limit: Option<u32>,
}

/// Input of `workspace.edit_provenance`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct EditProvenance {
    /// The entry.
    pub id: String,
    /// The person's correction (empty takes it back).
    pub text: String,
}

/// Input of `workspace.forget_provenance`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ForgetProvenance {
    /// The entries.
    pub ids: Vec<String>,
}
