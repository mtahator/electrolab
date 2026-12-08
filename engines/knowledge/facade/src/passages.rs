//! Passages, the hybrid index and locating quotes (contract: *Passages*, *Indexes*, *Locating*).
//!
//! The index is derived data under `index/` of the library folder: rebuilt from the papers when it
//! is missing or of an older chunker or embedding model.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use ep_bus::{CommandError, Cx};
use ep_document_contract::PageText;
use ep_knowledge_adapter_tantivy::Tantivy;
use ep_knowledge_contract::{
    CHUNKER, IndexInfo, IndexRequest, LocateRequest, Located, PaperId, Passage, PassageHit,
    PassageResults, PassageSearch, Scope, errors, events,
};
use ep_knowledge_core::fuse::{self, SHORT_LIST};
use ep_knowledge_core::index::{Embedder, ExactVectors, TextDoc, TextIndex, VectorIndex};
use ep_knowledge_core::locate::{self, PageChars};
use ep_knowledge_core::passage::{self, Section};
use ep_knowledge_core::split;
use ep_workspace_contract::{Paper, ProjectInfo};
use parking_lot::RwLock;
use serde::{Deserialize, Serialize};
use serde_json::json;

use super::{Knowledge, failed};

/// How many each list gives to the fusion.
const EACH: usize = 100;
/// Papers of an explicit scope indexed on the spot, at most.
const ON_THE_SPOT: usize = 20;

/// A paper's passages as kept on disk.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct Kept {
    chunker: u32,
    /// Content hash of the file they were made from.
    file: String,
    info: IndexInfo,
    passages: Vec<Passage>,
}

/// The index of one library.
pub(crate) struct Store {
    dir: PathBuf,
    text: Tantivy,
    vectors: RwLock<ExactVectors>,
    kept: RwLock<HashMap<String, Kept>>,
}

fn io(e: impl std::fmt::Display) -> CommandError {
    failed("index", e.to_string())
}

/// A file name for a model id.
fn safe(s: &str) -> String {
    s.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '.' {
                c
            } else {
                '_'
            }
        })
        .collect()
}

impl Store {
    fn open(dir: &Path, model: Option<&str>) -> Result<Self, CommandError> {
        let text = Tantivy::open(&dir.join("text")).map_err(io)?;
        let mut kept = HashMap::new();
        if let Ok(rd) = std::fs::read_dir(dir.join("passages")) {
            for f in rd.flatten() {
                if let Ok(b) = std::fs::read(f.path())
                    && let Ok(k) = serde_json::from_slice::<Kept>(&b)
                {
                    kept.insert(k.info.paper.to_string(), k);
                }
            }
        }
        let mut vectors = ExactVectors::new();
        if let Some(m) = model {
            let vd = dir.join("vectors").join(safe(m));
            for p in kept.keys() {
                if let (Ok(ids), Ok(bytes)) = (
                    std::fs::read(vd.join(format!("{p}.ids.json"))),
                    std::fs::read(vd.join(format!("{p}.f16"))),
                ) && let Ok(ids) = serde_json::from_slice::<Vec<String>>(&ids)
                {
                    vectors.import(p, &ids, &bytes);
                }
            }
        }
        Ok(Self {
            dir: dir.to_path_buf(),
            text,
            vectors: RwLock::new(vectors),
            kept: RwLock::new(kept),
        })
    }

    fn keep(&self, k: Kept, model: Option<&str>) -> Result<(), CommandError> {
        let p = k.info.paper.to_string();
        let pd = self.dir.join("passages");
        std::fs::create_dir_all(&pd).map_err(io)?;
        std::fs::write(
            pd.join(format!("{p}.json")),
            serde_json::to_vec(&k).map_err(io)?,
        )
        .map_err(io)?;
        if let Some(m) = model {
            let vd = self.dir.join("vectors").join(safe(m));
            std::fs::create_dir_all(&vd).map_err(io)?;
            let (ids, bytes) = self.vectors.read().export(&p);
            std::fs::write(
                vd.join(format!("{p}.ids.json")),
                serde_json::to_vec(&ids).map_err(io)?,
            )
            .map_err(io)?;
            std::fs::write(vd.join(format!("{p}.f16")), bytes).map_err(io)?;
        }
        self.kept.write().insert(p, k);
        Ok(())
    }

    fn passage(&self, id: &str) -> Option<Passage> {
        let (paper, n) = id.rsplit_once('/')?;
        let n: usize = n.parse().ok()?;
        self.kept.read().get(paper)?.passages.get(n).cloned()
    }
}

/// The pages as the locating core reads them.
pub(crate) fn chars(texts: &[PageText]) -> Vec<PageChars<'_>> {
    texts
        .iter()
        .map(|t| PageChars {
            page: t.page,
            text: &t.text,
            boxes: &t.boxes,
        })
        .collect()
}

impl Knowledge {
    /// Use `e` for vectors (tests; an embedding model through Inference later).
    pub fn use_embedder(&self, e: Arc<dyn Embedder>) {
        *self.embedder.write() = Some(e);
        *self.store.lock() = None;
    }

    fn model(&self) -> Option<String> {
        self.embedder.read().as_ref().map(|e| e.model())
    }

    /// The index of the library that is open.
    pub(crate) async fn store(&self, cx: &Cx) -> Result<Arc<Store>, CommandError> {
        let p: Option<ProjectInfo> = self.call(cx, "workspace.current", json!(null)).await?;
        let p = p.ok_or_else(|| failed("no_project", "open a library first"))?;
        let dir = PathBuf::from(&p.folder).join("index");
        let mut s = self.store.lock();
        if let Some(st) = s.as_ref()
            && st.dir == dir
        {
            return Ok(st.clone());
        }
        let st = Arc::new(Store::open(&dir, self.model().as_deref())?);
        *s = Some(st.clone());
        Ok(st)
    }

    /// Make a paper's passages and index them (when missing or old).
    ///
    /// # Errors
    /// The paper has no text, or an engine failed.
    pub async fn index_paper(&self, cx: &Cx, i: IndexRequest) -> Result<IndexInfo, CommandError> {
        let st = self.store(cx).await?;
        let item = self.item(cx, i.paper).await?;
        let model = self.model();
        if !i.force
            && let Some(k) = st.kept.read().get(&item.id)
            && k.chunker == CHUNKER
            && k.file == item.file.hash.to_string()
            && k.info.embedder == model
            && st.text.count(&item.id) == k.passages.len()
        {
            return Ok(k.info.clone());
        }
        let texts = self.page_texts(cx, &item.file).await?;
        let heads = self.headings(cx, &item.file).await;
        let plain: Vec<String> = texts.iter().map(|t| t.text.clone()).collect();
        let pieces = split::split(&split::without_running(&plain), &heads);
        let roles = split::roles(&pieces);
        let sections: Vec<Section> = pieces
            .iter()
            .zip(roles)
            .enumerate()
            .map(|(n, (p, r))| Section {
                id: format!("s{}", n + 1),
                title: ep_knowledge_core::head(&p.title, 160).to_string(),
                role: r.unwrap_or_default(),
                sentences: p.sentences(),
            })
            .collect();
        let paper = i.paper;
        let passages = passage::passages(&paper, &sections, &chars(&texts));
        if passages.is_empty() {
            return Err(failed(
                errors::NOT_INDEXED,
                "no passage of this paper could be placed",
            ));
        }
        let docs: Vec<TextDoc> = passages
            .iter()
            .map(|p| TextDoc {
                id: p.id.clone(),
                paper: item.id.clone(),
                text: p.text.clone(),
                section: p.section_title.clone(),
            })
            .collect();
        st.text.put(&item.id, &docs).map_err(io)?;
        let mut vectors = 0;
        if let Some(e) = self.embedder.read().clone() {
            let texts: Vec<String> = passages.iter().map(|p| p.text.clone()).collect();
            let mut all = vec![];
            for chunk in texts.chunks(32) {
                if cx.is_cancelled() {
                    return Err(CommandError::Cancelled);
                }
                all.extend(e.embed(chunk).map_err(|m| failed("embedding", m))?);
            }
            let ids: Vec<String> = passages.iter().map(|p| p.id.clone()).collect();
            let mut v = st.vectors.write();
            v.put(&item.id, &ids, &all);
            vectors = v.count(&item.id);
        }
        let info = IndexInfo {
            paper,
            passages: u32::try_from(passages.len()).unwrap_or(u32::MAX),
            vectors: u32::try_from(vectors).unwrap_or(u32::MAX),
            chunker: CHUNKER,
            embedder: model.clone(),
            made_ms: cx.clock.now_ms(),
        };
        st.keep(
            Kept {
                chunker: CHUNKER,
                file: item.file.hash.to_string(),
                info: info.clone(),
                passages,
            },
            model.as_deref(),
        )?;
        if let Ok(bus) = self.bus() {
            bus.events()
                .publish(events::INDEXED, json!(info), cx.clock.now_ms());
        }
        Ok(info)
    }

    /// What is indexed.
    pub(crate) async fn index_infos(
        &self,
        cx: &Cx,
        papers: Option<Vec<PaperId>>,
    ) -> Result<Vec<IndexInfo>, CommandError> {
        let st = self.store(cx).await?;
        let k = st.kept.read();
        let only: Option<HashSet<String>> =
            papers.map(|p| p.iter().map(ToString::to_string).collect());
        let mut out: Vec<IndexInfo> = k
            .values()
            .filter(|k| {
                only.as_ref()
                    .is_none_or(|o| o.contains(&k.info.paper.to_string()))
            })
            .map(|k| k.info.clone())
            .collect();
        out.sort_by_key(|i| i.paper.to_string());
        Ok(out)
    }

    /// The passages of a paper (made when missing).
    pub(crate) async fn passages_of(
        &self,
        cx: &Cx,
        paper: PaperId,
    ) -> Result<Vec<Passage>, CommandError> {
        self.index_paper(
            cx,
            IndexRequest {
                paper,
                force: false,
            },
        )
        .await?;
        let st = self.store(cx).await?;
        let k = st.kept.read();
        Ok(k.get(&paper.to_string())
            .map(|k| k.passages.clone())
            .unwrap_or_default())
    }

    /// The papers of a scope; `None` is the whole library.
    pub(crate) async fn scope_papers(
        &self,
        cx: &Cx,
        scope: &Scope,
    ) -> Result<Option<Vec<PaperId>>, CommandError> {
        if let Some(p) = &scope.papers {
            return Ok(Some(p.clone()));
        }
        if let Some(c) = &scope.collection {
            let papers: Vec<Paper> = self
                .call(
                    cx,
                    "workspace.list_papers",
                    json!({ "collection": c, "limit": 100_000, "offset": 0, "sort": "added" }),
                )
                .await?;
            return Ok(Some(papers.into_iter().map(|p| p.id).collect()));
        }
        Ok(None)
    }

    /// Hybrid search over passages.
    ///
    /// # Errors
    /// An engine failed.
    pub async fn search(&self, cx: &Cx, i: PassageSearch) -> Result<PassageResults, CommandError> {
        let papers = self.scope_papers(cx, &i.scope).await?;
        if let Some(ps) = &papers
            && ps.len() <= ON_THE_SPOT
        {
            for p in ps {
                match self
                    .index_paper(
                        cx,
                        IndexRequest {
                            paper: *p,
                            force: false,
                        },
                    )
                    .await
                {
                    Err(CommandError::Cancelled) => return Err(CommandError::Cancelled),
                    // A paper without text is simply not found.
                    Ok(_) | Err(_) => {}
                }
            }
        }
        let st = self.store(cx).await?;
        let allow: Option<HashSet<String>> =
            papers.map(|p| p.iter().map(ToString::to_string).collect());
        let t0 = std::time::Instant::now();
        let text = st.text.search(&i.query, allow.as_ref(), EACH).map_err(io)?;
        let text_us = elapsed(t0);
        let t1 = std::time::Instant::now();
        let embedder = self.embedder.read().clone();
        let mut used_vectors = false;
        let vectors = match embedder {
            Some(e) if !st.vectors.read().is_empty() => {
                used_vectors = true;
                let q = e
                    .embed(std::slice::from_ref(&i.query))
                    .map_err(|m| failed("embedding", m))?;
                q.first()
                    .map(|q| st.vectors.read().search(q, allow.as_ref(), EACH))
                    .unwrap_or_default()
            }
            _ => vec![],
        };
        let vector_us = elapsed(t1);
        let fused = fuse::rrf(&text, &vectors);
        let top = fused.first().map_or(1.0, |f| f.rrf).max(f32::EPSILON);
        let words = fuse::query_words(&i.query);
        let mut hits: Vec<PassageHit> = fused
            .iter()
            .take(SHORT_LIST)
            .filter_map(|f| {
                let p = st.passage(&f.id)?;
                let (score, terms) = fuse::rerank_score(f.rrf / top, &words, &p, &i.kinds);
                Some(PassageHit {
                    passage: p,
                    score,
                    text_rank: f.text_rank,
                    vector_rank: f.vector_rank,
                    terms,
                })
            })
            .filter(|h| i.kinds.is_empty() || i.kinds.contains(&h.passage.kind))
            .collect();
        hits.sort_by(|a, b| b.score.total_cmp(&a.score));
        hits.truncate(i.limit.unwrap_or(10).clamp(1, 50) as usize);
        Ok(PassageResults {
            hits,
            text_us,
            vector_us,
            used_vectors,
        })
    }

    /// A quote's exact place.
    ///
    /// # Errors
    /// The paper has no text, or an engine failed.
    pub async fn locate(&self, cx: &Cx, i: LocateRequest) -> Result<Option<Located>, CommandError> {
        let item = self.item(cx, i.paper).await?;
        let texts = self.page_texts(cx, &item.file).await?;
        Ok(located(&texts, &i.quote, i.page))
    }
}

/// Where `quote` stands in `texts`.
pub(crate) fn located(texts: &[PageText], quote: &str, near: Option<u32>) -> Option<Located> {
    let pages = chars(texts);
    let f = locate::locate(&pages, quote, near)?;
    let quads: Vec<_> = f
        .spans
        .iter()
        .flat_map(|&(pi, a, e)| locate::quads(&pages[pi], a, e))
        .collect();
    let matched = f
        .spans
        .iter()
        .map(|&(pi, a, e)| locate::printed(&pages[pi], a, e))
        .collect::<Vec<_>>()
        .join(" ");
    Some(Located {
        page: quads.first().map_or(pages[f.spans[0].0].page, |q| q.page),
        quads,
        exact: f.exact,
        score: f.score,
        matched,
    })
}

fn elapsed(t: std::time::Instant) -> u64 {
    u64::try_from(t.elapsed().as_micros()).unwrap_or(u64::MAX)
}
