//! Where a term is defined and used (KNO.9), and narrow judges (KNO.10).

use ep_types::{PageQuad, PaperId};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// Input of `knowledge.term_usage`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct TermRequest {
    /// The paper.
    pub paper: PaperId,
    /// The term as the person picked it (`Reynolds number`, `C_p`, `PINN`).
    pub term: String,
}

/// How often a term stands on a page.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct PageCount {
    /// 1-based page.
    pub page: u32,
    /// Times.
    pub count: u32,
}

/// One place a term stands.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Use {
    /// 1-based page.
    pub page: u32,
    /// The words around it.
    pub quote: String,
    /// The form found, as written.
    pub matched: String,
    /// Where the form stands on the page.
    pub quads: Vec<PageQuad>,
    /// The sentence defines the term.
    pub defines: bool,
}

/// Output of `knowledge.term_usage`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct TermUsage {
    /// The term asked.
    pub term: String,
    /// Every form looked for: as written, its abbreviation or written-out form.
    pub forms: Vec<String>,
    /// Times it stands in the paper (all forms, the references left out).
    pub total: u32,
    /// Times per page, pages in order.
    pub per_page: Vec<PageCount>,
    /// Places that define it, first one first.
    pub definitions: Vec<Use>,
    /// The other places, in page order.
    pub uses: Vec<Use>,
}

/// Input of `knowledge.judge`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct JudgeRequest {
    /// Which judge: `answers_question`, `supports_claim` or `is_definition`.
    pub judge: String,
    /// What is judged (a passage, or a sentence).
    pub text: String,
    /// What it is judged against (a question, a sentence, or a term).
    pub about: String,
}

/// A judge's answer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Verdict {
    /// The judge.
    pub judge: String,
    /// The judge's asset version.
    pub version: u32,
    /// The answer.
    pub yes: bool,
    /// The model's grade, 0 to 1.
    pub score: f32,
    /// Where yes begins.
    pub threshold: f32,
    /// The model that judged.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
}
