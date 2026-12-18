//! E5, E6, E8: the registry from the packs and the profiles, the edges, and pack pages near a
//! paper (design §16.4, §16.5, §16.7).

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use ep_bus::{CommandError, Cx};
use ep_connections_contract::profile::{ParagraphRole, Profile};
use ep_connections_contract::work::{LibraryMap, MapQuery, PackNear, PackNearQuery};
use ep_connections_contract::{Edge, MethodUse, PaperId, errors, events};
use ep_connections_core::profile;
use ep_connections_core::registry::Registry;
use ep_connections_core::{fuse, map};
use serde_json::json;

use crate::gather::same_embedder;
use crate::{Connections, failed, store_failed};

/// Memo kind of the fusion rules the kept edges were made by.
const FUSED: &str = "fuse";

impl Connections {
    /// The registry of the installed packs (kept until a pack or the project changes).
    pub(crate) async fn registry(&self, cx: &Cx) -> Result<Arc<Registry>, CommandError> {
        let _ = self.tables(cx).await?;
        if let Some(r) = self.registry.lock().as_ref() {
            return Ok(Arc::clone(r));
        }
        let mut r = Registry::new();
        for p in self.packs.packs().map_err(store_failed)? {
            let pages = self.packs.pages(&p.id).map_err(store_failed)?;
            r.add_pack(&p.id, &pages);
            for l in self.packs.links(&p.id).map_err(store_failed)? {
                let (Some(rel), Some(sentence), Some(from)) = (
                    l.relation,
                    l.sentence.as_deref(),
                    pages.get(l.from as usize),
                ) else {
                    continue;
                };
                r.add_pack_relation(&from.title, &l.to, rel, sentence);
            }
        }
        r.add_seed();
        let r = Arc::new(r);
        *self.registry.lock() = Some(Arc::clone(&r));
        Ok(r)
    }

    /// The registry with the library's papers in it, and their profiles with mentions made
    /// again with every name now known.
    pub(crate) async fn library_registry(
        &self,
        cx: &Cx,
    ) -> Result<(Registry, Vec<Profile>), CommandError> {
        let t = self.tables(cx).await?;
        let mut reg = (*self.registry(cx).await?).clone();
        let mut profiles = t.profiles().map_err(store_failed)?;
        // Names the papers learn first, so every paper's mentions see them.
        for p in &profiles {
            for m in &p.mentions {
                reg.add_mention(p.paper, m);
            }
        }
        for p in &profiles {
            reg.learn_from(p);
        }
        let known = reg.known();
        for p in &mut profiles {
            let text = p.text();
            p.mentions = profile::mentions(&text, &known);
            p.equations = profile::equations(&text, &p.lines);
            for m in &p.mentions {
                reg.add_mention(p.paper, m);
            }
        }
        Ok((reg, profiles))
    }

    /// Edges made by older rules are made again, once, before they are read (design §19.4):
    /// the profiles are kept, so nothing is read or embedded again.
    pub(crate) async fn fresh_edges(&self, cx: &Cx) -> Result<(), CommandError> {
        let t = self.tables(cx).await?;
        let now = fuse::FUSE_VERSION.to_string();
        if t.memo(FUSED, "version").map_err(store_failed)?.as_deref() == Some(now.as_str()) {
            return Ok(());
        }
        let _one = self.work.lock().await;
        // Nothing to make them from: the kept edges stay as they are.
        if t.profiles().map_err(store_failed)?.is_empty() {
            return t.put_memo(FUSED, "version", &now).map_err(store_failed);
        }
        self.relink(cx).await.map(|_| ())
    }

    /// The map of the papers asked for, or of every profiled paper (design §17.2).
    pub(crate) async fn library_map(
        &self,
        cx: &Cx,
        i: &MapQuery,
    ) -> Result<LibraryMap, CommandError> {
        self.fresh_edges(cx).await?;
        let t = self.tables(cx).await?;
        let (reg, profiles) = self.library_registry(cx).await?;
        let edges = t.edges().map_err(store_failed)?;
        let (chosen, missing) = match &i.papers {
            None => (profiles.clone(), Vec::new()),
            Some(ids) => {
                let by: BTreeMap<PaperId, &Profile> =
                    profiles.iter().map(|p| (p.paper, p)).collect();
                let mut seen = BTreeSet::new();
                let mut chosen = Vec::new();
                let mut missing = Vec::new();
                for id in ids.iter().filter(|id| seen.insert(**id)) {
                    match by.get(id) {
                        Some(p) => chosen.push((*p).clone()),
                        None => missing.push(*id),
                    }
                }
                (chosen, missing)
            }
        };
        let mut m = map::library_map(&chosen, &profiles, &reg, &edges);
        m.not_profiled = missing;
        Ok(m)
    }

    /// Make every edge, node and method use again (design §16.7). Explanations of edges whose
    /// evidence did not change are kept.
    pub(crate) async fn relink(&self, cx: &Cx) -> Result<usize, CommandError> {
        let t = self.tables(cx).await?;
        let (reg, profiles) = self.library_registry(cx).await?;
        let mut edges = fuse::edges(&profiles, &reg);
        let old: BTreeMap<String, Edge> = t
            .edges()
            .map_err(store_failed)?
            .into_iter()
            .map(|e| (e.id.clone(), e))
            .collect();
        for e in &mut edges {
            if let Some(o) = old.get(&e.id)
                && o.evidence == e.evidence
                && o.kind == e.kind
            {
                e.explanation.clone_from(&o.explanation);
            }
        }
        // Nodes the papers use, and the nodes they are related to.
        let mut kept_nodes: BTreeSet<usize> = BTreeSet::new();
        let mut uses: Vec<(PaperId, MethodUse)> = Vec::new();
        for p in &profiles {
            for u in reg.uses(p) {
                uses.push((p.paper, u));
            }
            for m in &p.mentions {
                if let Some(i) = reg.find(&m.name) {
                    kept_nodes.insert(i);
                    for r in &reg.node(i).relations {
                        kept_nodes.insert(r.other);
                    }
                }
            }
        }
        let mut nodes: Vec<_> = kept_nodes
            .iter()
            .map(|&i| {
                let n = reg.method_node(i);
                (n.id.clone(), n)
            })
            .collect::<BTreeMap<_, _>>()
            .into_values()
            .collect();
        // A relation names only a node that is kept (one step from what the papers use).
        let ids: BTreeSet<String> = nodes.iter().map(|n| n.id.clone()).collect();
        for n in &mut nodes {
            n.relations.retain(|r| ids.contains(&r.node));
        }
        t.replace_methods(&nodes, &uses).map_err(store_failed)?;
        t.replace_edges(&edges).map_err(store_failed)?;
        t.put_memo(FUSED, "version", &fuse::FUSE_VERSION.to_string())
            .map_err(store_failed)?;
        self.publish(
            cx,
            events::CHANGED,
            json!({ "edges": edges.len(), "papers": profiles.len() }),
        );
        Ok(edges.len())
    }

    /// Pack pages near a paper's method and abstract paragraphs, by meaning (design §16.5).
    pub(crate) async fn pack_near(
        &self,
        cx: &Cx,
        q: &PackNearQuery,
    ) -> Result<Vec<PackNear>, CommandError> {
        let limit = q.limit.unwrap_or(5).clamp(1, 50);
        let t = self.tables(cx).await?;
        let p = t
            .profile_data(q.paper)
            .map_err(store_failed)?
            .ok_or_else(|| failed(errors::NO_PROFILE, "profile the paper first"))?;
        let Some(model) = p.embedder.clone() else {
            return Ok(Vec::new());
        };
        let telling: Vec<usize> = p
            .paragraphs
            .iter()
            .enumerate()
            .filter(|(i, x)| {
                *i < p.vectors.len()
                    && matches!(x.role, ParagraphRole::Method | ParagraphRole::Abstract)
            })
            .map(|(i, _)| i)
            .take(30)
            .collect();
        let mut best: BTreeMap<(String, u32), PackNear> = BTreeMap::new();
        for pack in self.packs.packs().map_err(store_failed)? {
            if !self
                .packs
                .embedder(&pack.id)
                .map_err(store_failed)?
                .is_some_and(|e| same_embedder(&e, &model))
            {
                continue;
            }
            let pages = self.packs.pages(&pack.id).map_err(store_failed)?;
            for &i in &telling {
                for (n, score) in self
                    .packs
                    .nearest(&pack.id, &p.vectors[i], 3)
                    .map_err(store_failed)?
                {
                    let Some(par) = self.packs.paragraph(&pack.id, n).map_err(store_failed)? else {
                        continue;
                    };
                    let Some(page) = pages.get(par.page as usize) else {
                        continue;
                    };
                    let k = (pack.id.clone(), par.page);
                    if best.get(&k).is_none_or(|b| score > b.score) {
                        best.insert(
                            k,
                            PackNear {
                                pack: pack.id.clone(),
                                title: page.title.clone(),
                                url: page.url.clone(),
                                paragraph: par.text,
                                score,
                                from: p.paragraphs[i].n,
                                page: p.paragraphs[i].pages[0],
                            },
                        );
                    }
                }
            }
        }
        let mut v: Vec<PackNear> = best.into_values().collect();
        v.sort_by(|a, b| {
            b.score
                .total_cmp(&a.score)
                .then_with(|| a.title.cmp(&b.title))
        });
        v.truncate(limit);
        Ok(v)
    }
}
