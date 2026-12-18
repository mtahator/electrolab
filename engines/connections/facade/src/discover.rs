//! Discover from one paper (design §18): its references and the works citing it, as many levels
//! as the person chose, read through the Knowledge engine, embedded, and laid out in 3D.

use std::collections::{BTreeSet, HashMap};

use ep_bus::{CommandError, Cx};
use ep_connections_contract::work::{
    CiteLink, DiscoverLinksQuery, DiscoverMore, DiscoverRequest, DiscoveredWork, Discovery,
    LinkTopic, LinkTopics, NearLink, Reached, TopicCount, TopicKind, WorkKind,
};
use ep_connections_contract::{PaperId, errors, events};
use ep_connections_core::discover::{self, Walked, work_key};
use ep_connections_core::map::meaning_vector;
use ep_knowledge_contract::{NetworkSetting, ReferenceEntry, Work, WorkIds};
use ep_workspace_contract::Paper;
use serde_json::json;

use crate::{Connections, failed, store_failed};

/// Most works in one walk.
pub const MAX_WORKS: usize = 200;
/// Characters of "title. abstract" embedded.
const EMBED_CHARS: usize = 900;
const MEMO: &str = "discovery-2";
/// Works kept with the paper: the most alike to it (design §18.7).
pub const KEEP: usize = 60;
/// Bibliography entries read.
const MAX_BIBLIOGRAPHY: usize = 60;

fn dot(a: &[f32], b: &[f32]) -> f64 {
    a.iter()
        .zip(b)
        .map(|(x, y)| f64::from(*x) * f64::from(*y))
        .sum()
}

fn key_of(w: &Work) -> String {
    work_key(
        w.ids.doi.as_deref(),
        w.ids.arxiv.as_deref(),
        w.ids.openalex.as_deref(),
        &w.title,
    )
}

fn cut(s: &str, n: usize) -> String {
    s.chars().take(n).collect()
}

/// The works found so far, one record per work.
struct Walk {
    works: Vec<DiscoveredWork>,
    keys: HashMap<String, usize>,
    links: BTreeSet<(usize, usize)>,
    capped: bool,
}

impl Walk {
    /// The index of a work, added when it is new and there is room.
    fn add(&mut self, w: Work, level: u8, reached: Reached, via: usize) -> Option<usize> {
        let k = key_of(&w);
        if let Some(i) = self.keys.get(&k) {
            return Some(*i);
        }
        if self.works.len() >= MAX_WORKS {
            self.capped = true;
            return None;
        }
        let i = self.works.len();
        self.keys.insert(k, i);
        self.works.push(DiscoveredWork {
            work: w,
            level,
            reached,
            via: Some(via),
            at: [0.0; 3],
            flat: [0.0; 2],
            cluster: None,
            in_library: None,
            embedded: false,
            kind: WorkKind::Other,
            similarity: 0.0,
            phrases: Vec::new(),
            expanded: false,
        });
        Some(i)
    }
}

/// One stretch of a walk: from a work, so many levels, so many works from each.
#[derive(Clone, Copy)]
struct Step<'a> {
    /// The work to walk from (an index into the walk).
    from: usize,
    /// Its level: the first level walked is one more.
    base: u8,
    levels: u8,
    per_work: u32,
    /// The paper's own bibliography, read with its references, and whether sources know the
    /// paper (else only its bibliography is read); only when walking from the paper.
    own: Option<(&'a [Work], bool)>,
}

/// What a finished walk says of itself.
struct Done {
    paper: PaperId,
    levels: u8,
    per_work: u32,
    pool: usize,
    bibliography: usize,
    /// Works kept besides the paper, the most alike to it.
    keep: usize,
}

impl Connections {
    /// The walk kept for a paper's choices, else `not_found`.
    async fn kept(
        &self,
        cx: &Cx,
        paper: PaperId,
        levels: u8,
        per_work: u32,
    ) -> Result<(String, Discovery), CommandError> {
        let key = format!("{paper}:{levels}:{per_work}");
        let t = self.tables(cx).await?;
        let d = t
            .memo(MEMO, &key)
            .map_err(store_failed)?
            .and_then(|s| serde_json::from_str::<Discovery>(&s).ok())
            .ok_or_else(|| failed(errors::NOT_FOUND, "no walk is kept for these choices"))?;
        Ok((key, d))
    }

    /// Walk on from one work of a kept walk and add what is found to it (design §18.8). Every
    /// work it held stays, and every work found is kept, however unlike the paper.
    pub(crate) async fn discover_more(
        &self,
        cx: &Cx,
        i: &DiscoverMore,
    ) -> Result<Discovery, CommandError> {
        if !(1..=3).contains(&i.more_levels) || !(5..=20).contains(&i.more_per_work) {
            return Err(failed(
                errors::BAD_INPUT,
                "levels are 1 to 3 and works per work 5 to 20",
            ));
        }
        let (key, kept) = self.kept(cx, i.paper, i.levels, i.per_work).await?;
        if i.from >= kept.works.len() {
            return Err(failed(errors::BAD_INPUT, "no such work in the walk"));
        }
        self.network_on(cx).await?;
        let progress = |level: u8, read: usize, works: usize| {
            self.publish(
                cx,
                events::DISCOVERING,
                json!({ "paper": i.paper, "level": level, "read": read, "works": works }),
            );
        };
        let mut walk = Walk {
            keys: kept
                .works
                .iter()
                .enumerate()
                .map(|(k, w)| (key_of(&w.work), k))
                .collect(),
            links: kept.links.iter().map(|l| (l.from, l.to)).collect(),
            works: kept.works,
            capped: false,
        };
        let before = walk.works.len();
        walk.works[i.from].expanded = true;
        let base = walk.works[i.from].level;
        let asked = self
            .walk_on(
                cx,
                &mut walk,
                Step {
                    from: i.from,
                    base,
                    levels: i.more_levels,
                    per_work: i.more_per_work,
                    own: None,
                },
                &progress,
            )
            .await?;
        let added = walk.works.len() - before;
        let all = walk.works.len();
        let d = self
            .finish(
                cx,
                walk,
                Done {
                    paper: i.paper,
                    levels: i.levels,
                    per_work: i.per_work,
                    pool: kept.pool + added,
                    bibliography: kept.bibliography,
                    keep: all,
                },
            )
            .await?;
        self.publish(
            cx,
            events::DISCOVERING,
            json!({ "paper": i.paper, "level": base.saturating_add(i.more_levels), "read": asked, "works": all, "done": true }),
        );
        if let Ok(s) = serde_json::to_string(&d) {
            let t = self.tables(cx).await?;
            t.put_memo(MEMO, &key, &s).map_err(store_failed)?;
        }
        Ok(d)
    }

    /// What each link of a kept walk is about (design §18.8): the phrase both works use and few
    /// others do. Asks nothing of the network or of a model.
    pub(crate) async fn discover_links(
        &self,
        cx: &Cx,
        q: &DiscoverLinksQuery,
    ) -> Result<LinkTopics, CommandError> {
        let (_, d) = self.kept(cx, q.paper, q.levels, q.per_work).await?;
        let works: Vec<Walked> = d
            .works
            .iter()
            .map(|w| {
                Walked::of(
                    &w.work.title,
                    w.work.r#abstract.as_deref(),
                    w.work.venue.as_deref(),
                    None,
                )
            })
            .collect();
        let mut seen: BTreeSet<(usize, usize)> = BTreeSet::new();
        let mut pairs: Vec<(usize, usize, bool)> = Vec::new();
        for l in &d.links {
            if seen.insert((l.from.min(l.to), l.from.max(l.to))) {
                pairs.push((l.from, l.to, true));
            }
        }
        for l in &d.near {
            if seen.insert((l.a.min(l.b), l.a.max(l.b))) {
                pairs.push((l.a, l.b, false));
            }
        }
        let ab: Vec<(usize, usize)> = pairs.iter().map(|&(a, b, _)| (a, b)).collect();
        let topics = discover::link_topics(&works, &ab);
        let mut count: Vec<TopicCount> = Vec::new();
        for t in topics.iter().flatten() {
            let k = discover::topic_key(&t.name);
            match count.iter_mut().find(|c| discover::topic_key(&c.name) == k) {
                Some(c) => c.links += 1,
                None => count.push(TopicCount {
                    name: t.name.clone(),
                    links: 1,
                    kind: Some(t.kind),
                }),
            }
        }
        // Methods and equations before phrases; among each, the most links first.
        count.sort_by(|a, b| {
            let phrase = |c: &TopicCount| c.kind == Some(TopicKind::Phrase);
            phrase(a)
                .cmp(&phrase(b))
                .then(b.links.cmp(&a.links))
                .then(a.name.cmp(&b.name))
        });
        // The works of the walk each work cites, to tell the references two works share.
        let mut cited: Vec<BTreeSet<usize>> = vec![BTreeSet::new(); d.works.len()];
        for l in &d.links {
            if let Some(c) = cited.get_mut(l.from) {
                c.insert(l.to);
            }
        }
        Ok(LinkTopics {
            links: pairs
                .into_iter()
                .zip(topics)
                .map(|((a, b, cites), about)| {
                    let both = cited
                        .get(a)
                        .zip(cited.get(b))
                        .map_or(0, |(x, y)| x.intersection(y).count());
                    LinkTopic {
                        a,
                        b,
                        cites,
                        shared_refs: u32::try_from(both).unwrap_or(u32::MAX),
                        kind: about.as_ref().map(|t| t.kind),
                        a_name: about.as_ref().and_then(|t| t.a.clone()),
                        b_name: about.as_ref().and_then(|t| t.b.clone()),
                        relation: about.as_ref().and_then(|t| t.relation),
                        topic: about.map(|t| t.name),
                    }
                })
                .collect(),
            topics: count,
        })
    }

    /// Walk the references and citations of one paper and keep the works most alike to it
    /// (design §18, §18.7).
    #[allow(clippy::too_many_lines)] // the walk's steps in the order of the design
    pub(crate) async fn discover(
        &self,
        cx: &Cx,
        i: &DiscoverRequest,
    ) -> Result<Discovery, CommandError> {
        if !(1..=3).contains(&i.levels) || !(5..=20).contains(&i.per_work) {
            return Err(failed(
                errors::BAD_INPUT,
                "levels are 1 to 3 and works per work 5 to 20",
            ));
        }
        let t = self.tables(cx).await?;
        if i.kept_only {
            let mut newest: Option<Discovery> = None;
            for levels in 1..=3u8 {
                for per in [5u32, 10, 20] {
                    let k = format!("{}:{levels}:{per}", i.paper);
                    if let Some(d) = t
                        .memo(MEMO, &k)
                        .map_err(store_failed)?
                        .and_then(|s| serde_json::from_str::<Discovery>(&s).ok())
                        && newest.as_ref().is_none_or(|n| d.made_ms > n.made_ms)
                    {
                        newest = Some(d);
                    }
                }
            }
            let mut d = newest
                .ok_or_else(|| failed(errors::NOT_FOUND, "no walk is kept for this paper"))?;
            discover::refresh(&mut d);
            return Ok(d);
        }
        let memo_key = format!("{}:{}:{}", i.paper, i.levels, i.per_work);
        if !i.again
            && let Some(kept) = t.memo(MEMO, &memo_key).map_err(store_failed)?
            && let Ok(mut d) = serde_json::from_str::<Discovery>(&kept)
        {
            discover::refresh(&mut d);
            return Ok(d);
        }
        self.network_on(cx).await?;
        let paper: Paper = self
            .call(cx, "workspace.get_paper", json!({ "id": i.paper }))
            .await?;
        let (start, known) = self.start_work(cx, &paper).await?;
        let progress = |level: u8, read: usize, works: usize| {
            self.publish(
                cx,
                events::DISCOVERING,
                json!({ "paper": i.paper, "level": level, "read": read, "works": works }),
            );
        };

        let mut walk = Walk {
            works: Vec::new(),
            keys: HashMap::new(),
            links: BTreeSet::new(),
            capped: false,
        };
        walk.keys.insert(key_of(&start), 0);
        walk.works.push(DiscoveredWork {
            work: start,
            level: 0,
            reached: Reached::Start,
            via: None,
            at: [0.0; 3],
            flat: [0.0; 2],
            cluster: None,
            in_library: Some(i.paper),
            embedded: false,
            kind: WorkKind::Other,
            similarity: 1.0,
            phrases: Vec::new(),
            expanded: false,
        });
        // The paper's own bibliography first (design §18.7).
        let bibliography = self.bibliography(cx, i.paper, &progress).await?;
        let read_from_bibliography = bibliography.len();
        let asked = self
            .walk_on(
                cx,
                &mut walk,
                Step {
                    from: 0,
                    base: 0,
                    levels: i.levels,
                    per_work: i.per_work,
                    own: Some((&bibliography, known)),
                },
                &progress,
            )
            .await?;
        let pool = walk.works.len();
        let d = self
            .finish(
                cx,
                walk,
                Done {
                    paper: i.paper,
                    levels: i.levels,
                    per_work: i.per_work,
                    pool,
                    bibliography: read_from_bibliography,
                    keep: KEEP,
                },
            )
            .await?;
        self.publish(
            cx,
            events::DISCOVERING,
            json!({ "paper": i.paper, "level": i.levels, "read": asked, "works": pool, "done": true }),
        );
        if let Ok(s) = serde_json::to_string(&d) {
            t.put_memo(MEMO, &memo_key, &s).map_err(store_failed)?;
        }
        Ok(d)
    }

    /// Scholarly sources may be asked: else `network_off`.
    async fn network_on(&self, cx: &Cx) -> Result<(), CommandError> {
        let net: NetworkSetting = self
            .call(cx, "knowledge.network_setting", json!(null))
            .await?;
        if !net.allowed || net.air_gapped {
            return Err(failed(
                errors::NETWORK_OFF,
                "scholarly sources are off: allow them in Settings → Sources",
            ));
        }
        Ok(())
    }

    /// Walk `levels` levels out from one work of the walk, `per_work` references and citing works
    /// from each; the number of works asked about.
    async fn walk_on(
        &self,
        cx: &Cx,
        walk: &mut Walk,
        step: Step<'_>,
        progress: &impl Fn(u8, usize, usize),
    ) -> Result<usize, CommandError> {
        let mut frontier = vec![step.from];
        let mut asked = 0usize;
        for l in 1..=step.levels {
            let level = step.base.saturating_add(l);
            let mut ahead = Vec::new();
            for &from in &frontier {
                if walk.capped {
                    break;
                }
                progress(level, asked, walk.works.len());
                asked += 1;
                let own = step.own.filter(|_| from == 0);
                let (refs, cites) = if own.is_some_and(|(_, known)| !known) {
                    (Ok(Vec::new()), Ok(Vec::new()))
                } else {
                    let ask =
                        json!({ "work": walk.works[from].work.clone(), "limit": step.per_work });
                    (
                        self.call::<Vec<Work>>(cx, "knowledge.work_references", ask.clone())
                            .await,
                        self.call::<Vec<Work>>(cx, "knowledge.citing", ask).await,
                    )
                };
                for r in [&refs, &cites] {
                    if let Err(CommandError::Cancelled) = r {
                        return Err(CommandError::Cancelled);
                    }
                }
                let mut refs = refs.unwrap_or_default();
                if let Some((bibliography, _)) = own {
                    let mut mine = bibliography.to_vec();
                    mine.append(&mut refs);
                    refs = mine;
                }
                for w in refs {
                    if let Some(j) = walk.add(w, level, Reached::Reference, from)
                        && j != from
                    {
                        walk.links.insert((from, j));
                        if walk.works[j].level == level {
                            ahead.push(j);
                        }
                    }
                }
                for w in cites.unwrap_or_default() {
                    if let Some(j) = walk.add(w, level, Reached::Citing, from)
                        && j != from
                    {
                        walk.links.insert((j, from));
                        if walk.works[j].level == level {
                            ahead.push(j);
                        }
                    }
                }
                if own.is_some() && walk.works.len() == 1 {
                    return Err(failed(
                        errors::SOURCE_FAILED,
                        "nothing to walk: the paper has no bibliography that could be read and no source knows it",
                    ));
                }
            }
            ahead.sort_unstable();
            ahead.dedup();
            frontier = ahead;
        }
        Ok(asked)
    }

    /// Keep the works most alike to the paper (`keep`), place them, and tell each one's kind and
    /// phrases.
    async fn finish(&self, cx: &Cx, mut walk: Walk, done: Done) -> Result<Discovery, CommandError> {
        self.mark_library(cx, &mut walk).await?;
        let vectors = self.work_vectors(cx, &walk, done.paper).await?;
        let kinds = self.kind_vectors(cx, &vectors).await?;
        let walked: Vec<Walked> = walk
            .works
            .iter()
            .zip(&vectors)
            .map(|(w, v)| {
                Walked::of(
                    &w.work.title,
                    w.work.r#abstract.as_deref(),
                    w.work.venue.as_deref(),
                    v.clone(),
                )
            })
            .collect();
        let links: Vec<CiteLink> = walk
            .links
            .iter()
            .map(|&(from, to)| CiteLink { from, to })
            .collect();
        let arranged = discover::arrange(&walked, &links, done.keep);
        let kept_at: HashMap<usize, usize> = arranged
            .kept
            .iter()
            .enumerate()
            .map(|(k, w)| (*w, k))
            .collect();
        let mut works = Vec::with_capacity(arranged.kept.len());
        for (k, &w) in arranged.kept.iter().enumerate() {
            let mut d = walk.works[w].clone();
            let meaning = vectors[w].as_ref().and_then(|v| {
                kinds
                    .as_ref()
                    .map(|ks| ks.iter().map(|q| dot(v, q)).collect::<Vec<f64>>())
            });
            d.kind = discover::work_kind(
                &d.work.title,
                d.work.r#abstract.as_deref().unwrap_or(""),
                meaning.as_deref(),
            );
            d.via = d.via.and_then(|v| kept_at.get(&v).copied());
            d.at = arranged.layout.at[k];
            d.flat = arranged.layout.flat[k];
            d.cluster = arranged.layout.cluster[k];
            d.embedded = vectors[w].is_some();
            #[allow(clippy::cast_possible_truncation)] // 0–1
            {
                d.similarity = arranged.to_paper[k] as f32;
            }
            works.push(d);
        }
        #[allow(clippy::cast_possible_truncation)] // 0–1
        let near: Vec<NearLink> = arranged
            .near
            .iter()
            .map(|&(a, b, s)| NearLink {
                a,
                b,
                similarity: s as f32,
            })
            .collect();
        let kept_walked: Vec<Walked> = arranged.kept.iter().map(|&w| walked[w].clone()).collect();
        for (d, p) in works.iter_mut().zip(discover::work_phrases(&kept_walked)) {
            d.phrases = p;
        }
        Ok(Discovery {
            paper: done.paper,
            levels: done.levels,
            per_work: done.per_work,
            works,
            links: arranged.links,
            near,
            pool: done.pool,
            bibliography: done.bibliography,
            clusters: arranged.layout.clusters,
            made_ms: cx.clock.now_ms(),
            capped: walk.capped,
        })
    }

    /// The paper's bibliography, each entry resolved with the network (at most 60).
    async fn bibliography(
        &self,
        cx: &Cx,
        paper: PaperId,
        progress: &impl Fn(u8, usize, usize),
    ) -> Result<Vec<Work>, CommandError> {
        let entries = match self
            .call::<Vec<ReferenceEntry>>(cx, "knowledge.references", json!({ "paper": paper }))
            .await
        {
            Ok(e) => e,
            Err(CommandError::Cancelled) => return Err(CommandError::Cancelled),
            Err(_) => return Ok(Vec::new()),
        };
        let mut out = Vec::new();
        for (n, e) in entries.into_iter().take(MAX_BIBLIOGRAPHY).enumerate() {
            progress(1, n, out.len());
            let w = match self
                .call::<Work>(
                    cx,
                    "knowledge.resolve_reference",
                    json!({ "paper": paper, "index": e.index, "network": true }),
                )
                .await
            {
                Ok(w) => Some(w),
                Err(CommandError::Cancelled) => return Err(CommandError::Cancelled),
                Err(_) => e.work,
            };
            if let Some(w) = w.filter(|w| !w.title.trim().is_empty()) {
                out.push(w);
            }
        }
        Ok(out)
    }

    /// The paper as scholarly sources know it: its DOI, else the work found by its title.
    /// `false` when no source knows it (it is then walked from its bibliography alone).
    async fn start_work(&self, cx: &Cx, p: &Paper) -> Result<(Work, bool), CommandError> {
        let title = p.title.clone().unwrap_or_else(|| p.original_name.clone());
        let doi = p
            .doi
            .as_deref()
            .map(str::trim)
            .filter(|d| !d.is_empty())
            .map(str::to_string);
        let mine = Work {
            ids: WorkIds {
                doi: doi.clone(),
                ..WorkIds::default()
            },
            title: title.clone(),
            authors: p.authors.clone(),
            ..Work::default()
        };
        if doi.is_some() {
            return Ok((mine, true));
        }
        if p.title.is_none() {
            return Ok((mine, false));
        }
        let found: Vec<Work> = match self
            .call(
                cx,
                "knowledge.scholar_search",
                json!({ "query": title, "limit": 3 }),
            )
            .await
        {
            Ok(f) => f,
            Err(CommandError::Cancelled) => return Err(CommandError::Cancelled),
            Err(_) => Vec::new(),
        };
        let want = work_key(None, None, None, &title);
        Ok(found
            .into_iter()
            .find(|w| work_key(None, None, None, &w.title) == want)
            .map_or((mine, false), |w| (w, true)))
    }

    /// The meaning of each kind's sentence, to tell the kind of a work (design §18.7).
    async fn kind_vectors(
        &self,
        cx: &Cx,
        works: &[Option<Vec<f32>>],
    ) -> Result<Option<Vec<Vec<f32>>>, CommandError> {
        let Some(dims) = works.iter().flatten().map(Vec::len).next() else {
            return Ok(None);
        };
        let texts: Vec<String> = discover::KIND_SENTENCES
            .iter()
            .map(|s| (*s).to_string())
            .collect();
        Ok(self
            .embed(cx, &texts, "passage")
            .await?
            .map(|(_, v)| v)
            .filter(|v| v.len() == texts.len() && v.iter().all(|x| x.len() == dims)))
    }

    /// Mark the works that are papers of the library.
    async fn mark_library(&self, cx: &Cx, walk: &mut Walk) -> Result<(), CommandError> {
        let all: Vec<Paper> = self
            .call(
                cx,
                "workspace.list_papers",
                json!({ "offset": 0, "sort": "added" }),
            )
            .await?;
        let mut by: HashMap<String, PaperId> = HashMap::new();
        for p in &all {
            if let Some(d) = p.doi.as_deref() {
                by.insert(work_key(Some(d), None, None, ""), p.id);
            }
            if let Some(t) = p.title.as_deref() {
                by.insert(work_key(None, None, None, t), p.id);
            }
        }
        for w in walk.works.iter_mut().skip(1) {
            let doi = w
                .work
                .ids
                .doi
                .as_deref()
                .map(|d| work_key(Some(d), None, None, ""));
            let title = work_key(None, None, None, &w.work.title);
            w.in_library = doi
                .and_then(|k| by.get(&k).copied())
                .or_else(|| by.get(&title).copied());
        }
        Ok(())
    }

    /// The meaning of each work: "title. abstract" embedded; the paper by its own profile when it
    /// has one of the same model.
    async fn work_vectors(
        &self,
        cx: &Cx,
        walk: &Walk,
        paper: PaperId,
    ) -> Result<Vec<Option<Vec<f32>>>, CommandError> {
        let texts: Vec<String> = walk
            .works
            .iter()
            .map(|w| {
                let a = w.work.r#abstract.as_deref().unwrap_or("");
                cut(&format!("{}. {a}", w.work.title), EMBED_CHARS)
            })
            .collect();
        let Some((model, vs)) = self.embed(cx, &texts, "passage").await? else {
            return Ok(vec![None; walk.works.len()]);
        };
        let mut out: Vec<Option<Vec<f32>>> = vs.into_iter().map(Some).collect();
        out.resize(walk.works.len(), None);
        let t = self.tables(cx).await?;
        let own = t
            .profiles()
            .map_err(store_failed)?
            .into_iter()
            .find(|p| p.paper == paper && p.embedder.as_deref() == Some(model.as_str()));
        if let Some(v) = own.as_ref().and_then(meaning_vector) {
            #[allow(clippy::cast_possible_truncation)] // a unit vector fits f32
            let v: Vec<f32> = v.into_iter().map(|x| x as f32).collect();
            if out
                .first()
                .and_then(Option::as_ref)
                .is_some_and(|f| f.len() == v.len())
            {
                out[0] = Some(v);
            }
        }
        Ok(out)
    }
}
