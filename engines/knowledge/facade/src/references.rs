//! References and scholarly sources (KNO.7–8, CONTRACT.md *References*): a paper's reference list
//! with what is known of each entry, looked up in scholarly sources only when the person allows the
//! network; papers citing or related to a work; an open-access copy added on request; the log.

use std::collections::{BTreeMap, VecDeque};
use std::path::PathBuf;
use std::sync::Arc;

use ep_bus::{CommandError, Cx};
use ep_document_contract::Reference;
use ep_knowledge_adapter_scholar::{Fetch, Lookup, OnEntry, Scholar, parse};
use ep_knowledge_contract::{
    FetchFulltext, Fetched, NetworkEntry, NetworkSetting, PaperId, ReferenceEntry,
    ResolveReference, ScholarName, ScholarSearch, Work, WorkIds, WorkLinks, WorkRequest, errors,
    events,
};
use ep_workspace_contract::{Paper, PaperDigest};
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::{Knowledge, failed};

/// Most entries kept in the network log.
const LOG: usize = 1000;
/// Version of what is kept with a paper.
const KEPT: u32 = 1;

/// What the network side holds.
#[derive(Default)]
pub(crate) struct Net {
    fetch: Option<Arc<dyn Fetch>>,
    file: Option<PathBuf>,
    setting: NetworkSetting,
    /// The client of the library open (its cache is under the library's `index/scholar`).
    scholar: Option<(PathBuf, Arc<Scholar>)>,
    log: VecDeque<NetworkEntry>,
}

/// Kept with a paper: the entries looked up, by index.
#[derive(Debug, Default, Serialize, Deserialize)]
struct Kept {
    version: u32,
    works: BTreeMap<u32, Work>,
}

/// A work from the entry alone (no network).
/// A title as the PDF's text layer gives it, tidied: an accent set apart from its letter is put
/// back on it ("Castell ´ o" → "Castelló") or dropped when it belongs to nothing, and a word broken
/// at the end of a line is joined ("predic- tive" → "predictive").
fn tidy_title(s: &str) -> String {
    const MARKS: [(char, &str, &str); 6] = [
        ('\u{b4}', "aeiouyncszAEIOUY", "áéíóúýńćśźÁÉÍÓÚÝ"),
        ('\u{2c7}', "cszrneCSZRNE", "čšžřňěČŠŽŘŇĚ"),
        ('\u{a8}', "aeiouyAEIOU", "äëïöüÿÄËÏÖÜ"),
        ('\u{2dc}', "anoANO", "ãñõÃÑÕ"),
        ('\u{2c6}', "aeiouAEIOU", "âêîôûÂÊÎÔÛ"),
        ('`', "aeiouAEIOU", "àèìòùÀÈÌÒÙ"),
    ];
    let chars: Vec<char> = s.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    while i < chars.len() {
        let Some((_, from, to)) = MARKS.iter().find(|(m, _, _)| *m == chars[i]) else {
            out.push(chars[i]);
            i += 1;
            continue;
        };
        let mut j = i + 1;
        while chars.get(j) == Some(&' ') {
            j += 1;
        }
        let after_letter = out
            .trim_end()
            .chars()
            .last()
            .is_some_and(char::is_alphabetic);
        let fragment = j == i + 1 || chars.get(j + 1).is_none_or(|x| !x.is_alphabetic());
        let k = chars
            .get(j)
            .and_then(|n| from.chars().position(|f| f == *n));
        match k {
            // The accent's letter: put together again.
            Some(k) if after_letter && fragment => {
                let kept = out.trim_end().len();
                out.truncate(kept);
                out.extend(to.chars().nth(k));
                i = j + 1;
            }
            // An accent that belongs to nothing is left out.
            _ => i += 1,
        }
    }
    // A word broken at the end of a line: "predic- tive".
    let words: Vec<&str> = out.split_whitespace().collect();
    let mut joined = String::new();
    for (n, w) in words.iter().enumerate() {
        joined.push_str(w);
        let broken = w.chars().count() > 1
            && w.ends_with('-')
            && words
                .get(n + 1)
                .is_some_and(|x| x.starts_with(char::is_lowercase));
        if broken {
            joined.pop();
        } else if n + 1 < words.len() {
            joined.push(' ');
        }
    }
    joined
}

fn entry_work(r: &Reference) -> Work {
    let doi = r.doi.as_deref().map(parse::clean_doi);
    let arxiv = r.arxiv.as_deref().map(parse::clean_arxiv);
    Work {
        links: WorkLinks {
            pdf: arxiv.as_ref().map(|a| format!("https://arxiv.org/pdf/{a}")),
            doi: doi.as_ref().map(|d| format!("https://doi.org/{d}")),
            page: r
                .url
                .clone()
                .or_else(|| arxiv.as_ref().map(|a| format!("https://arxiv.org/abs/{a}"))),
        },
        open_access: arxiv.is_some(),
        ids: WorkIds {
            doi,
            arxiv,
            ..WorkIds::default()
        },
        title: tidy_title(r.title.as_deref().unwrap_or(&r.text)),
        authors: r.authors.clone(),
        year: r.year.as_deref().and_then(|y| y.get(..4)?.parse().ok()),
        sources: vec![ScholarName::Entry],
        ..Work::default()
    }
}

/// What to look an entry up by.
fn lookup(r: &Reference) -> Lookup {
    let family = r.authors.first().map(|a| {
        let a = a.trim();
        // "Raissi, M." or "M. Raissi".
        a.split_once(',').map_or_else(
            || a.split_whitespace().last().unwrap_or(a).to_string(),
            |(f, _)| f.trim().to_string(),
        )
    });
    Lookup {
        doi: r.doi.clone(),
        arxiv: r.arxiv.clone(),
        title: r
            .title
            .clone()
            .filter(|t| t.split_whitespace().count() >= 3),
        author: family,
        year: r.year.as_deref().and_then(|y| y.get(..4)?.parse().ok()),
    }
}

/// The paper in the library that is this work, by DOI or title.
fn in_library(w: &Work, papers: &[Paper]) -> Option<PaperId> {
    papers
        .iter()
        .find(|p| {
            (w.ids.doi.is_some()
                && p.doi.as_deref().map(parse::clean_doi).as_deref() == w.ids.doi.as_deref())
                || p.title.as_deref().is_some_and(|t| {
                    t.split_whitespace().count() >= 3 && parse::same_work(t, None, w)
                })
        })
        .map(|p| p.id)
}

fn network_failed(e: &str) -> CommandError {
    failed(errors::SOURCE_FAILED, e.to_string())
}

impl Knowledge {
    /// Ask scholarly sources through `fetch` (the network, or recorded answers in tests); the
    /// person's choice is kept in `setting` (off until they turn it on).
    pub fn use_scholar(&self, fetch: Arc<dyn Fetch>, setting: Option<PathBuf>) {
        let mut n = self.net.lock();
        n.setting = setting
            .as_ref()
            .and_then(|f| std::fs::read_to_string(f).ok())
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default();
        n.fetch = Some(fetch);
        n.file = setting;
        n.scholar = None;
    }

    pub(crate) fn network_setting(&self) -> NetworkSetting {
        self.net.lock().setting.clone()
    }

    pub(crate) fn set_network(&self, s: NetworkSetting) -> Result<NetworkSetting, CommandError> {
        let mut n = self.net.lock();
        if let Some(f) = &n.file {
            if let Some(d) = f.parent() {
                std::fs::create_dir_all(d).map_err(|e| failed("io", e.to_string()))?;
            }
            let text = serde_json::to_string_pretty(&s).unwrap_or_default();
            std::fs::write(f, text).map_err(|e| failed("io", e.to_string()))?;
        }
        n.setting = s.clone();
        Ok(s)
    }

    pub(crate) fn network_log(&self, limit: usize) -> Vec<NetworkEntry> {
        self.net
            .lock()
            .log
            .iter()
            .rev()
            .take(limit)
            .cloned()
            .collect()
    }

    /// The client, when the person allows the network.
    async fn scholar(&self, cx: &Cx) -> Result<Arc<Scholar>, CommandError> {
        let st = self.store(cx).await?;
        let cache = st.dir.join("scholar");
        let mut n = self.net.lock();
        if !n.setting.allowed {
            return Err(failed(
                errors::NETWORK_OFF,
                "looking up references needs the network; allow it in Settings",
            ));
        }
        if let Some((d, s)) = &n.scholar
            && *d == cache
        {
            return Ok(s.clone());
        }
        let fetch = n
            .fetch
            .clone()
            .ok_or_else(|| failed(errors::NETWORK_OFF, "no network here"))?;
        let bus = self.bus.read().clone();
        let me = self.me.read().clone();
        let on: OnEntry = Arc::new(move |e: &NetworkEntry| {
            if let Some(k) = me.upgrade() {
                let mut n = k.net.lock();
                n.log.push_back(e.clone());
                while n.log.len() > LOG {
                    n.log.pop_front();
                }
            }
            if let Some(b) = bus.upgrade() {
                b.events().publish(events::NETWORK, json!(e), e.at_ms);
            }
        });
        let s = Arc::new(Scholar::new(fetch, Some(cache.clone())).on_entry(on));
        n.scholar = Some((cache, s.clone()));
        Ok(s)
    }

    async fn reference_list(
        &self,
        cx: &Cx,
        paper: PaperId,
    ) -> Result<Vec<Reference>, CommandError> {
        let item = self.item(cx, paper).await?;
        self.call(cx, "document.references", json!({ "file": item.file }))
            .await
    }

    async fn kept_works(&self, cx: &Cx, paper: PaperId) -> Result<Kept, CommandError> {
        let v: Vec<PaperDigest> = self
            .call(cx, "workspace.get_references", json!({ "papers": [paper] }))
            .await?;
        Ok(v.into_iter()
            .next()
            .and_then(|d| serde_json::from_value::<Kept>(d.data).ok())
            .filter(|k| k.version == KEPT)
            .unwrap_or_default())
    }

    async fn all_papers(&self, cx: &Cx) -> Vec<Paper> {
        self.call(
            cx,
            "workspace.list_papers",
            json!({ "limit": 10_000, "offset": 0, "sort": "added" }),
        )
        .await
        .unwrap_or_default()
    }

    /// A paper's reference list, with what is known of each entry.
    ///
    /// # Errors
    /// The paper or its text could not be read.
    pub async fn references(
        &self,
        cx: &Cx,
        paper: PaperId,
    ) -> Result<Vec<ReferenceEntry>, CommandError> {
        let refs = self.reference_list(cx, paper).await?;
        let kept = self.kept_works(cx, paper).await?;
        let papers = self.all_papers(cx).await;
        Ok(refs
            .iter()
            .map(|r| {
                let looked = kept.works.get(&r.index).cloned();
                let resolved = looked.is_some();
                let work = looked.unwrap_or_else(|| entry_work(r));
                ReferenceEntry {
                    index: r.index,
                    label: r.label.clone(),
                    text: r.text.clone(),
                    page: r.page,
                    rect: r.rect,
                    in_library: in_library(&work, &papers).filter(|p| *p != paper),
                    work: Some(work),
                    resolved,
                }
            })
            .collect())
    }

    /// One entry as a work: from the entry alone, or looked up in scholarly sources.
    ///
    /// # Errors
    /// No such entry; the network is not allowed; every source failed.
    pub async fn resolve_reference(
        &self,
        cx: &Cx,
        i: ResolveReference,
    ) -> Result<Work, CommandError> {
        let refs = self.reference_list(cx, i.paper).await?;
        let r = refs.iter().find(|r| r.index == i.index).ok_or_else(|| {
            failed(
                "not_found",
                format!("the paper has no reference {}", i.index),
            )
        })?;
        let mut kept = self.kept_works(cx, i.paper).await?;
        if let Some(w) = kept.works.get(&i.index) {
            return Ok(w.clone());
        }
        let offline = entry_work(r);
        if !i.network {
            return Ok(offline);
        }
        let scholar = self.scholar(cx).await?;
        let found = scholar
            .resolve(&lookup(r))
            .await
            .map_err(|e| network_failed(&e))?;
        let Some(found) = found else {
            return Ok(offline);
        };
        let mut w = parse::merge(found, offline);
        w.sources.retain(|s| *s != ScholarName::Entry);
        kept.version = KEPT;
        kept.works.insert(i.index, w.clone());
        let _: Option<()> = self
            .call(
                cx,
                "workspace.save_references",
                json!({ "paper": i.paper, "data": kept }),
            )
            .await?;
        Ok(w)
    }

    /// Works matching words.
    ///
    /// # Errors
    /// The network is not allowed; every source failed.
    pub async fn scholar_search(
        &self,
        cx: &Cx,
        i: ScholarSearch,
    ) -> Result<Vec<Work>, CommandError> {
        let s = self.scholar(cx).await?;
        s.search(
            &i.query,
            &i.sources.unwrap_or_default(),
            i.limit.unwrap_or(10).clamp(1, 50),
        )
        .await
        .map_err(|e| network_failed(&e))
    }

    /// Papers citing a work.
    ///
    /// # Errors
    /// The network is not allowed; every source failed.
    pub async fn citing(&self, cx: &Cx, i: WorkRequest) -> Result<Vec<Work>, CommandError> {
        let s = self.scholar(cx).await?;
        s.citing(&i.work, i.limit.unwrap_or(10).clamp(1, 50))
            .await
            .map_err(|e| network_failed(&e))
    }

    /// Papers related to a work.
    ///
    /// # Errors
    /// The network is not allowed; every source failed.
    pub async fn related(&self, cx: &Cx, i: WorkRequest) -> Result<Vec<Work>, CommandError> {
        let s = self.scholar(cx).await?;
        s.related(&i.work, i.limit.unwrap_or(10).clamp(1, 50))
            .await
            .map_err(|e| network_failed(&e))
    }

    /// The open-access copy of a work, added to the library (a person's action).
    ///
    /// # Errors
    /// No free copy; the network is not allowed; it could not be had or is not a PDF.
    pub async fn fetch_fulltext(&self, cx: &Cx, i: FetchFulltext) -> Result<Fetched, CommandError> {
        let w = &i.work;
        let Some(url) = w.links.pdf.clone().filter(|_| w.open_access) else {
            return Err(failed(
                errors::NOT_OPEN_ACCESS,
                "no open-access copy is known",
            ));
        };
        if !(url.starts_with("https://") || url.starts_with("http://")) {
            return Err(failed(
                errors::NOT_OPEN_ACCESS,
                "the copy's address is not on the web",
            ));
        }
        let s = self.scholar(cx).await?;
        let source = if url.contains("arxiv.org") {
            ScholarName::Arxiv
        } else if url.contains("europepmc.org") {
            ScholarName::EuropePmc
        } else {
            *w.sources.first().unwrap_or(&ScholarName::OpenAlex)
        };
        let bytes = s
            .download(source, &url)
            .await
            .map_err(|e| network_failed(&e))?;
        if !bytes.starts_with(b"%PDF") {
            return Err(failed(errors::NOT_OPEN_ACCESS, "the copy is not a PDF"));
        }
        let dir = std::env::temp_dir().join("electropaper-fetched");
        tokio::fs::create_dir_all(&dir)
            .await
            .map_err(|e| failed("io", e.to_string()))?;
        let name: String = w
            .title
            .chars()
            .map(|c| {
                if c.is_alphanumeric() || c == ' ' || c == '-' {
                    c
                } else {
                    '_'
                }
            })
            .take(80)
            .collect();
        let path = dir.join(format!("{}.pdf", name.trim()));
        tokio::fs::write(&path, &bytes)
            .await
            .map_err(|e| failed("io", e.to_string()))?;
        let added: Result<serde_json::Value, _> = self
            .call(
                cx,
                "workspace.add_file",
                json!({ "path": path.to_string_lossy(), "source_url": url }),
            )
            .await;
        let _ = tokio::fs::remove_file(&path).await;
        let added = added?;
        let paper: PaperId = serde_json::from_value(added["paper"]["id"].clone())
            .map_err(|e| failed("io", e.to_string()))?;
        Ok(Fetched { paper })
    }
}

#[cfg(test)]
mod tests {
    use super::tidy_title;

    #[test]
    fn a_title_is_tidied_of_what_the_text_layer_breaks() {
        assert_eq!(tidy_title("Costa-Castell \u{b4} o"), "Costa-Castelló");
        assert_eq!(
            tidy_title("\u{b4} All you need to know about model"),
            "All you need to know about model"
        );
        assert_eq!(
            tidy_title("Beyond the- \u{2c7} ory: the challenge"),
            "Beyond theory: the challenge"
        );
        assert_eq!(
            tidy_title("Model predic- \u{b4} tive control"),
            "Model predictive control"
        );
        assert_eq!(tidy_title("State of \u{b4} the art"), "State of the art");
        assert_eq!(
            tidy_title("Data-driven control of non-linear systems"),
            "Data-driven control of non-linear systems"
        );
    }
}
