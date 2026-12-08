//! What is asked of which source, and in which order (CONTRACT.md, *References*).

use ep_knowledge_contract::{ScholarName, Work};
use percent_encoding::{AsciiSet, NON_ALPHANUMERIC, utf8_percent_encode};

use crate::client::Scholar;
use crate::parse;

/// Where each source answers.
pub mod base {
    /// OpenAlex.
    pub const OPENALEX: &str = "https://api.openalex.org";
    /// Semantic Scholar graph API.
    pub const S2: &str = "https://api.semanticscholar.org/graph/v1";
    /// Semantic Scholar recommendations.
    pub const S2_RECOMMEND: &str = "https://api.semanticscholar.org/recommendations/v1";
    /// arXiv.
    pub const ARXIV: &str = "https://export.arxiv.org/api/query";
    /// Crossref.
    pub const CROSSREF: &str = "https://api.crossref.org";
    /// Europe PMC.
    pub const EUROPEPMC: &str = "https://www.ebi.ac.uk/europepmc/webservices/rest/search";
    /// English Wikipedia's API.
    pub const WIKIPEDIA: &str = "https://en.wikipedia.org/w/api.php";
}

const S2_FIELDS: &str =
    "title,authors,venue,year,abstract,externalIds,openAccessPdf,isOpenAccess,citationCount,url";

/// Encoded in a query: all but letters, digits and `-._~`.
const QUERY: &AsciiSet = &NON_ALPHANUMERIC
    .remove(b'-')
    .remove(b'.')
    .remove(b'_')
    .remove(b'~');
/// Encoded in an id within a path: `/` and `:` kept too (DOIs).
const PATH: &AsciiSet = &QUERY.remove(b'/').remove(b':');

fn enc(s: &str) -> String {
    utf8_percent_encode(s, QUERY).to_string()
}

fn id(s: &str) -> String {
    utf8_percent_encode(s, PATH).to_string()
}

/// What a reference gives to look it up with.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Lookup {
    /// DOI.
    pub doi: Option<String>,
    /// arXiv id.
    pub arxiv: Option<String>,
    /// Title.
    pub title: Option<String>,
    /// First author's family name.
    pub author: Option<String>,
    /// Year.
    pub year: Option<u32>,
}

/// URLs, one place (tests record answers by them).
pub mod url {
    use super::{S2_FIELDS, base, enc, id as pid};

    /// Crossref work by DOI.
    #[must_use]
    pub fn crossref_doi(doi: &str) -> String {
        format!("{}/works/{}", base::CROSSREF, pid(doi))
    }
    /// Crossref search.
    #[must_use]
    pub fn crossref_search(q: &str, n: u32) -> String {
        format!(
            "{}/works?query.bibliographic={}&rows={n}",
            base::CROSSREF,
            enc(q)
        )
    }
    /// OpenAlex work by DOI.
    #[must_use]
    pub fn openalex_doi(doi: &str) -> String {
        format!("{}/works/doi:{}", base::OPENALEX, pid(doi))
    }
    /// OpenAlex work by id.
    #[must_use]
    pub fn openalex_id(id: &str) -> String {
        format!("{}/works/{id}", base::OPENALEX)
    }
    /// OpenAlex search (by title when `title`).
    #[must_use]
    pub fn openalex_search(q: &str, n: u32, title: bool) -> String {
        if title {
            format!(
                "{}/works?filter=title.search:{}&per-page={n}",
                base::OPENALEX,
                enc(q)
            )
        } else {
            format!("{}/works?search={}&per-page={n}", base::OPENALEX, enc(q))
        }
    }
    /// OpenAlex works citing a work.
    #[must_use]
    pub fn openalex_citing(id: &str, n: u32) -> String {
        format!(
            "{}/works?filter=cites:{id}&sort=cited_by_count:desc&per-page={n}",
            base::OPENALEX
        )
    }
    /// OpenAlex works by ids.
    #[must_use]
    pub fn openalex_ids(ids: &[String]) -> String {
        format!(
            "{}/works?filter=openalex:{}&per-page={}",
            base::OPENALEX,
            ids.join("|"),
            ids.len()
        )
    }
    /// Semantic Scholar paper by id (`DOI:…`, `ARXIV:…`, or its own).
    #[must_use]
    pub fn s2_paper(id: &str) -> String {
        format!("{}/paper/{}?fields={S2_FIELDS}", base::S2, pid(id))
    }
    /// Semantic Scholar search.
    #[must_use]
    pub fn s2_search(q: &str, n: u32) -> String {
        format!(
            "{}/paper/search?query={}&limit={n}&fields={S2_FIELDS}",
            base::S2,
            enc(q)
        )
    }
    /// Semantic Scholar citing papers.
    #[must_use]
    pub fn s2_citing(id: &str, n: u32) -> String {
        format!(
            "{}/paper/{}/citations?limit={n}&fields={S2_FIELDS}",
            base::S2,
            pid(id)
        )
    }
    /// Semantic Scholar related papers.
    #[must_use]
    pub fn s2_related(id: &str, n: u32) -> String {
        format!(
            "{}/papers/forpaper/{}?limit={n}&fields={S2_FIELDS}",
            base::S2_RECOMMEND,
            pid(id)
        )
    }
    /// arXiv by id.
    #[must_use]
    pub fn arxiv_id(id: &str) -> String {
        format!("{}?id_list={}", base::ARXIV, enc(id))
    }
    /// arXiv search.
    #[must_use]
    pub fn arxiv_search(q: &str, n: u32) -> String {
        format!(
            "{}?search_query=all:{}&max_results={n}",
            base::ARXIV,
            enc(q)
        )
    }
    /// Europe PMC search.
    #[must_use]
    pub fn europepmc(q: &str, n: u32) -> String {
        format!(
            "{}?query={}&format=json&resultType=core&pageSize={n}",
            base::EUROPEPMC,
            enc(q)
        )
    }
    /// Wikipedia search: the plain-text introduction and address of the pages found.
    #[must_use]
    pub fn wikipedia_search(q: &str, n: u32) -> String {
        format!(
            "{}?action=query&format=json&formatversion=2&generator=search&gsrsearch={}&gsrlimit={n}&prop=extracts%7Cinfo&exintro=1&explaintext=1&exlimit={n}&inprop=url",
            base::WIKIPEDIA,
            enc(q)
        )
    }
}

fn json(body: Option<String>) -> serde_json::Value {
    body.and_then(|b| serde_json::from_str(&b).ok())
        .unwrap_or_default()
}

impl Scholar {
    /// A work by DOI: Crossref, enriched by OpenAlex.
    ///
    /// # Errors
    /// Every source failed.
    pub async fn by_doi(&self, doi: &str) -> Result<Option<Work>, String> {
        let doi = parse::clean_doi(doi);
        let a = self
            .get(ScholarName::Crossref, &url::crossref_doi(&doi))
            .await;
        let b = self
            .get(ScholarName::OpenAlex, &url::openalex_doi(&doi))
            .await;
        if let (Err(e), Err(_)) = (&a, &b) {
            return Err(e.clone());
        }
        let a = a
            .ok()
            .flatten()
            .map(|x| parse::crossref_list(&json(Some(x))))
            .and_then(|l| l.into_iter().next());
        let b = b
            .ok()
            .flatten()
            .and_then(|x| parse::openalex(&json(Some(x))));
        Ok(match (a, b) {
            (Some(a), Some(b)) => Some(parse::merge(a, b)),
            (a, b) => a.or(b),
        })
    }

    /// A work by arXiv id.
    ///
    /// # Errors
    /// arXiv failed.
    pub async fn by_arxiv(&self, id: &str) -> Result<Option<Work>, String> {
        let id = parse::clean_arxiv(id);
        let body = self.get(ScholarName::Arxiv, &url::arxiv_id(&id)).await?;
        Ok(body.and_then(|b| {
            parse::arxiv(&b)
                .into_iter()
                .find(|w| w.ids.arxiv.as_deref() == Some(id.as_str()))
        }))
    }

    /// A work by title (and first author, year): OpenAlex, then Semantic Scholar; only a title
    /// that matches is taken.
    ///
    /// # Errors
    /// Every source failed.
    pub async fn by_title(
        &self,
        title: &str,
        author: Option<&str>,
        year: Option<u32>,
    ) -> Result<Option<Work>, String> {
        let a = self
            .get(ScholarName::OpenAlex, &url::openalex_search(title, 5, true))
            .await;
        if let Ok(Some(b)) = &a
            && let Some(w) = parse::openalex_list(&json(Some(b.clone())))
                .into_iter()
                .find(|w| fits(title, author, year, w))
        {
            return Ok(Some(w));
        }
        let q = author.map_or_else(|| title.to_string(), |au| format!("{title} {au}"));
        let b = self
            .get(ScholarName::SemanticScholar, &url::s2_search(&q, 5))
            .await;
        if let Ok(Some(x)) = &b
            && let Some(w) = parse::s2_list(&json(Some(x.clone())))
                .into_iter()
                .find(|w| fits(title, author, year, w))
        {
            return Ok(Some(w));
        }
        match (a, b) {
            (Err(e), Err(_)) => Err(e),
            _ => Ok(None),
        }
    }

    /// A reference looked up: by DOI, by arXiv id, else by title.
    ///
    /// # Errors
    /// Every source asked failed.
    pub async fn resolve(&self, l: &Lookup) -> Result<Option<Work>, String> {
        let mut found: Option<Work> = None;
        let mut err = None;
        if let Some(d) = &l.doi {
            match self.by_doi(d).await {
                Ok(w) => found = w,
                Err(e) => err = Some(e),
            }
        }
        if let Some(a) = &l.arxiv {
            match self.by_arxiv(a).await {
                Ok(Some(w)) => found = Some(found.map_or(w.clone(), |f| parse::merge(f, w))),
                Ok(None) => {}
                Err(e) => err = Some(e),
            }
        }
        if found.is_none()
            && let Some(t) = &l.title
        {
            match self.by_title(t, l.author.as_deref(), l.year).await {
                Ok(w) => found = w,
                Err(e) => err = Some(e),
            }
        }
        // A free copy: OpenAlex knows most; Semantic Scholar when it does not.
        if let Some(w) = &found
            && w.links.pdf.is_none()
            && !w.sources.contains(&ScholarName::SemanticScholar)
        {
            let id = w
                .ids
                .doi
                .as_ref()
                .map(|d| format!("DOI:{d}"))
                .or_else(|| w.ids.arxiv.as_ref().map(|a| format!("ARXIV:{a}")));
            if let Some(id) = id
                && let Ok(Some(b)) = self
                    .get(ScholarName::SemanticScholar, &url::s2_paper(&id))
                    .await
                && let Some(s) = parse::s2(&json(Some(b)))
            {
                found = found.map(|f| parse::merge(f, s));
            }
        }
        match (found, err) {
            (None, Some(e)) => Err(e),
            (f, _) => Ok(f),
        }
    }

    /// Works matching words, from the sources asked (default OpenAlex, then Semantic Scholar).
    ///
    /// # Errors
    /// Every source failed.
    pub async fn search(
        &self,
        q: &str,
        sources: &[ScholarName],
        n: u32,
    ) -> Result<Vec<Work>, String> {
        let sources = if sources.is_empty() {
            &[ScholarName::OpenAlex, ScholarName::SemanticScholar][..]
        } else {
            sources
        };
        let mut out: Vec<Work> = vec![];
        let mut err = None;
        let mut any = false;
        for s in sources {
            let (u, read): (String, fn(&str) -> Vec<Work>) = match s {
                ScholarName::OpenAlex => (url::openalex_search(q, n, false), |b| {
                    parse::openalex_list(&json(Some(b.to_string())))
                }),
                ScholarName::SemanticScholar => (url::s2_search(q, n), |b| {
                    parse::s2_list(&json(Some(b.to_string())))
                }),
                ScholarName::Crossref => (url::crossref_search(q, n), |b| {
                    parse::crossref_list(&json(Some(b.to_string())))
                }),
                ScholarName::EuropePmc => (url::europepmc(q, n), |b| {
                    parse::europepmc_list(&json(Some(b.to_string())))
                }),
                ScholarName::Arxiv => (url::arxiv_search(q, n), parse::arxiv),
                ScholarName::Wikipedia => (url::wikipedia_search(q, n), |b| {
                    parse::wikipedia(&json(Some(b.to_string())))
                }),
                ScholarName::Entry => continue,
            };
            match self.get(*s, &u).await {
                Ok(b) => {
                    any = true;
                    for w in b.map(|b| read(&b)).unwrap_or_default() {
                        add(&mut out, w);
                    }
                }
                Err(e) => err = Some(e),
            }
            if out.len() >= n as usize {
                break;
            }
        }
        out.truncate(n as usize);
        match err {
            Some(e) if !any => Err(e),
            _ => Ok(out),
        }
    }

    /// The OpenAlex id of a work, looked up by DOI when missing.
    async fn openalex_of(&self, w: &Work) -> Option<String> {
        if let Some(i) = &w.ids.openalex {
            return Some(i.clone());
        }
        let d = w.ids.doi.as_ref()?;
        let b = self
            .get(ScholarName::OpenAlex, &url::openalex_doi(d))
            .await
            .ok()??;
        parse::openalex(&json(Some(b)))?.ids.openalex
    }

    fn s2_id(w: &Work) -> Option<String> {
        w.ids
            .s2
            .clone()
            .or_else(|| w.ids.doi.as_ref().map(|d| format!("DOI:{d}")))
            .or_else(|| w.ids.arxiv.as_ref().map(|a| format!("ARXIV:{a}")))
    }

    /// Papers citing a work, most cited first: OpenAlex, else Semantic Scholar.
    ///
    /// # Errors
    /// Every source failed.
    pub async fn citing(&self, w: &Work, n: u32) -> Result<Vec<Work>, String> {
        let mut err = None;
        if let Some(id) = self.openalex_of(w).await {
            match self
                .get(ScholarName::OpenAlex, &url::openalex_citing(&id, n))
                .await
            {
                Ok(Some(b)) => {
                    let l = parse::openalex_list(&json(Some(b)));
                    if !l.is_empty() {
                        return Ok(l);
                    }
                }
                Ok(None) => {}
                Err(e) => err = Some(e),
            }
        }
        if let Some(id) = Self::s2_id(w) {
            match self
                .get(ScholarName::SemanticScholar, &url::s2_citing(&id, n))
                .await
            {
                Ok(b) => return Ok(parse::s2_list(&json(b))),
                Err(e) => err = Some(e),
            }
        }
        err.map_or(Ok(vec![]), Err)
    }

    /// Papers related to a work: OpenAlex's related works, else Semantic Scholar's
    /// recommendations.
    ///
    /// # Errors
    /// Every source failed.
    pub async fn related(&self, w: &Work, n: u32) -> Result<Vec<Work>, String> {
        let mut err = None;
        if let Some(id) = self.openalex_of(w).await {
            match self
                .get(ScholarName::OpenAlex, &url::openalex_id(&id))
                .await
            {
                Ok(Some(b)) => {
                    let mut ids = parse::openalex_related(&json(Some(b)));
                    ids.truncate(n as usize);
                    if !ids.is_empty() {
                        match self
                            .get(ScholarName::OpenAlex, &url::openalex_ids(&ids))
                            .await
                        {
                            Ok(b) => return Ok(parse::openalex_list(&json(b))),
                            Err(e) => err = Some(e),
                        }
                    }
                }
                Ok(None) => {}
                Err(e) => err = Some(e),
            }
        }
        if let Some(id) = Self::s2_id(w) {
            match self
                .get(ScholarName::SemanticScholar, &url::s2_related(&id, n))
                .await
            {
                Ok(b) => return Ok(parse::s2_list(&json(b))),
                Err(e) => err = Some(e),
            }
        }
        err.map_or(Ok(vec![]), Err)
    }
}

fn fits(title: &str, author: Option<&str>, year: Option<u32>, w: &Work) -> bool {
    parse::same_work(title, year, w)
        && author.is_none_or(|a| {
            let a = a.to_lowercase();
            w.authors.is_empty() || w.authors.iter().any(|x| x.to_lowercase().contains(&a))
        })
}

/// Add a work to a list, merging it into one it repeats (same DOI, arXiv id or title).
fn add(out: &mut Vec<Work>, w: Work) {
    let same = |a: &Work| {
        (a.ids.doi.is_some() && a.ids.doi == w.ids.doi)
            || (a.ids.arxiv.is_some() && a.ids.arxiv == w.ids.arxiv)
            || a.title.eq_ignore_ascii_case(&w.title)
    };
    if let Some(i) = out.iter().position(same) {
        let a = out.remove(i);
        out.insert(i, parse::merge(a, w));
    } else {
        out.push(w);
    }
}
