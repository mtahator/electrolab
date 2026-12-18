//! The method registry (design §7, §16.4, E5): method nodes with all their names, their
//! relations and the papers that use them. Built from the packs (titles, redirects, aliases,
//! relation sentences) and from the papers (mentions and the names their sentences join).

use std::collections::{BTreeMap, BTreeSet, HashMap};

use ep_connections_contract::pack::PackPage;
use ep_connections_contract::profile::{Mention, Profile};
use ep_connections_contract::{MethodNode, MethodUse, NodeName, NodeRelation, PaperId, Relation};

use crate::names::key;
use crate::profile::{self, KnownNames};

/// A relation between two nodes, with the sentence that states it.
#[derive(Clone, Debug, PartialEq)]
pub struct Stated {
    /// How the node stands to `other`.
    pub relation: Relation,
    /// The other node.
    pub other: usize,
    /// The sentence, word for word.
    pub quote: String,
    /// Where it was read: a pack page title or a paper id.
    pub seen_in: String,
}

/// One method.
#[derive(Clone, Debug, Default)]
pub struct Node {
    /// Stable id: `wiki:<page id>` for a pack page, `m:<key>` for a name met in papers.
    pub id: String,
    /// Its canonical name (the pack title, or the first name met).
    pub name: String,
    /// Every name, once per key, with where it was seen.
    pub names: Vec<NodeName>,
    /// Keys of its names.
    pub keys: BTreeSet<String>,
    /// Abbreviations seen with its names (not used to join).
    pub shorts: BTreeSet<String>,
    /// Relations stated in texts.
    pub relations: Vec<Stated>,
    /// The pack page (pack id, page index), when it is one.
    pub page: Option<(String, u32)>,
    /// Papers that name it.
    pub papers: BTreeSet<PaperId>,
}

/// The registry.
#[derive(Clone, Debug, Default)]
pub struct Registry {
    nodes: Vec<Node>,
    by_key: HashMap<String, usize>,
    /// Joined nodes point to the node they joined (union–find).
    joined: Vec<usize>,
}

/// Phrases that join two names, or relate two methods (design §7 and §16.4). The left name is
/// the one before the phrase.
const PHRASES: &[(&str, Relation)] = &[
    ("also known as", Relation::Equivalent),
    ("also called", Relation::Equivalent),
    ("also referred to as", Relation::Equivalent),
    ("referred to as", Relation::Equivalent),
    ("a.k.a.", Relation::Equivalent),
    ("aka", Relation::Equivalent),
    ("is equivalent to", Relation::Equivalent),
    ("are equivalent", Relation::Equivalent),
    ("is identical to", Relation::Equivalent),
    ("is the same as", Relation::Equivalent),
    ("is known as", Relation::Equivalent),
    ("known as", Relation::Equivalent),
    ("is a special case of", Relation::SpecialCaseOf),
    ("is a particular case of", Relation::SpecialCaseOf),
    ("special case of", Relation::SpecialCaseOf),
    ("is a generalization of", Relation::GeneralisationOf),
    ("is a generalisation of", Relation::GeneralisationOf),
    ("generalizes", Relation::GeneralisationOf),
    ("generalises", Relation::GeneralisationOf),
    ("is a variant of", Relation::VariantOf),
    ("is a modification of", Relation::VariantOf),
    ("variant of", Relation::VariantOf),
    ("is closely related to", Relation::SameFamily),
    ("closely related to", Relation::SameFamily),
];

/// The flipped relation (how `b` stands to `a`).
#[must_use]
pub fn flipped(r: Relation) -> Relation {
    match r {
        Relation::SpecialCaseOf => Relation::GeneralisationOf,
        Relation::GeneralisationOf => Relation::SpecialCaseOf,
        other => other,
    }
}

impl Registry {
    /// An empty registry.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// How many nodes (joined ones count once).
    #[must_use]
    pub fn len(&self) -> usize {
        (0..self.nodes.len()).filter(|&i| self.root(i) == i).count()
    }

    /// No nodes.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }

    fn root(&self, mut i: usize) -> usize {
        while self.joined[i] != i {
            i = self.joined[i];
        }
        i
    }

    /// The node a name's key belongs to.
    #[must_use]
    pub fn find(&self, name: &str) -> Option<usize> {
        self.by_key.get(&key(name)).map(|&i| self.root(i))
    }

    /// The node with this id.
    #[must_use]
    pub fn by_id(&self, id: &str) -> Option<usize> {
        self.nodes
            .iter()
            .position(|n| n.id == id)
            .map(|i| self.root(i))
    }

    /// A node (its root).
    #[must_use]
    pub fn node(&self, i: usize) -> &Node {
        &self.nodes[self.root(i)]
    }

    /// Every node (roots only).
    pub fn nodes(&self) -> impl Iterator<Item = (usize, &Node)> {
        (0..self.nodes.len())
            .filter(|&i| self.root(i) == i)
            .map(|i| (i, &self.nodes[i]))
    }

    /// All names, for finding mentions.
    #[must_use]
    pub fn known(&self) -> KnownNames {
        let mut k = KnownNames::default();
        for n in &self.nodes {
            for nm in &n.names {
                k.add(&nm.name);
            }
        }
        k
    }

    fn new_node(&mut self, id: String, name: &str, seen_in: Option<&str>) -> usize {
        let i = self.nodes.len();
        self.nodes.push(Node {
            id,
            name: name.to_owned(),
            ..Node::default()
        });
        self.joined.push(i);
        self.add_name(i, name, None, seen_in);
        i
    }

    /// Add a name to a node; a key that belongs to another node joins the two.
    fn add_name(&mut self, i: usize, name: &str, field: Option<&str>, seen_in: Option<&str>) {
        let k = key(name);
        if k.is_empty() {
            return;
        }
        let i = self.root(i);
        match self.by_key.get(&k).copied() {
            Some(j) if self.root(j) != i => {
                self.join(i, j);
            }
            Some(_) => {}
            None => {
                self.by_key.insert(k.clone(), i);
            }
        }
        let i = self.root(i);
        let n = &mut self.nodes[i];
        if n.keys.insert(k) {
            n.names.push(NodeName {
                name: name.to_owned(),
                field: field.map(str::to_owned),
                seen_in: seen_in.map(str::to_owned),
            });
        }
    }

    /// Join two nodes into one (the one with a pack page, else the older, stays).
    fn join(&mut self, a: usize, b: usize) {
        let (a, b) = (self.root(a), self.root(b));
        if a == b {
            return;
        }
        let (keep, gone) = if self.nodes[b].page.is_some() && self.nodes[a].page.is_none() {
            (b, a)
        } else {
            (a.min(b), a.max(b))
        };
        self.joined[gone] = keep;
        let g = std::mem::take(&mut self.nodes[gone]);
        let id = g.id.clone();
        self.nodes[gone].id = id;
        let k = &mut self.nodes[keep];
        for nm in g.names {
            if k.keys.insert(key(&nm.name)) {
                k.names.push(nm);
            }
        }
        k.keys.extend(g.keys);
        k.shorts.extend(g.shorts);
        k.relations.extend(g.relations);
        k.papers.extend(g.papers);
        if k.page.is_none() {
            k.page = g.page;
        }
    }

    /// Two pack pages are one method only when a redirect or alias says so; distinct pages
    /// never join by name alone. Each page becomes a node `wiki:<page id>`.
    pub fn add_pack(&mut self, pack: &str, pages: &[PackPage]) {
        for (n, p) in pages.iter().enumerate() {
            let id = format!("wiki:{}", p.page_id);
            let i = if let Some(i) = self.by_id(&id) {
                i
            } else {
                let i = self.new_node(id, &p.title, Some(&p.title));
                #[allow(clippy::cast_possible_truncation)] // page index of a pack
                {
                    self.nodes[i].page = Some((pack.to_owned(), n as u32));
                }
                i
            };
            for r in p.redirects.iter().chain(&p.aliases) {
                // A redirect key already used by another page is not taken over.
                if self.find(r).is_none() {
                    self.add_name(i, r, None, Some(&p.title));
                }
            }
        }
    }

    /// The names and relations known without a pack ([`crate::seed`]), added after the packs:
    /// a name a pack page already holds stays with its page, and two pages a row calls one
    /// method are related as equivalent, not joined.
    pub fn add_seed(&mut self) {
        use crate::seed::{RELATED, SAME, SEEN_IN};
        for row in SAME {
            let Some((first, _)) = row.first() else {
                continue;
            };
            // The node the row lives in: one a pack page holds, else any that holds a name.
            let held: Vec<usize> = row.iter().filter_map(|(n, _)| self.find(n)).collect();
            let home = held
                .iter()
                .copied()
                .find(|&i| self.node(i).page.is_some())
                .or_else(|| held.first().copied())
                .unwrap_or_else(|| {
                    self.new_node(format!("m:{}", key(first)), first, Some(SEEN_IN))
                });
            for (name, field) in *row {
                let home = self.root(home);
                match self.find(name) {
                    Some(i)
                        if i != home
                            && self.node(i).page.is_some()
                            && self.node(home).page.is_some() =>
                    {
                        let said = format!("{} is also known as {}.", self.node(home).name, name);
                        self.relate(home, i, Relation::Equivalent, &said, SEEN_IN);
                    }
                    _ => {
                        self.add_name(home, name, Some(field), Some(SEEN_IN));
                        // A name kept before without its field gets it.
                        let k = key(name);
                        let home = self.root(home);
                        if let Some(n) = self.nodes[home]
                            .names
                            .iter_mut()
                            .find(|n| key(&n.name) == k)
                            && n.field.is_none()
                        {
                            n.field = Some((*field).to_owned());
                        }
                    }
                }
            }
        }
        for name in crate::seed::KNOWN {
            if self.find(name).is_none() {
                self.new_node(format!("m:{}", key(name)), name, Some(SEEN_IN));
            }
        }
        for (from, relation, to, sentence) in RELATED {
            let a = self
                .find(from)
                .unwrap_or_else(|| self.new_node(format!("m:{}", key(from)), from, Some(SEEN_IN)));
            let b = self
                .find(to)
                .unwrap_or_else(|| self.new_node(format!("m:{}", key(to)), to, Some(SEEN_IN)));
            self.relate(a, b, *relation, sentence, SEEN_IN);
        }
    }

    /// A relation a pack page's sentence states about another page.
    pub fn add_pack_relation(&mut self, from: &str, to: &str, relation: Relation, sentence: &str) {
        let (Some(a), Some(b)) = (self.find(from), self.find(to)) else {
            return;
        };
        self.relate(a, b, relation, sentence, from);
    }

    fn relate(&mut self, a: usize, b: usize, relation: Relation, quote: &str, seen_in: &str) {
        let (a, b) = (self.root(a), self.root(b));
        if a == b {
            return;
        }
        let st = |other| Stated {
            relation,
            other,
            quote: quote.to_owned(),
            seen_in: seen_in.to_owned(),
        };
        if !self.nodes[a]
            .relations
            .iter()
            .any(|r| r.other == b && r.relation == relation)
        {
            self.nodes[a].relations.push(st(b));
        }
        let back = Stated {
            relation: flipped(relation),
            ..st(a)
        };
        if !self.nodes[b]
            .relations
            .iter()
            .any(|r| r.other == a && r.relation == back.relation)
        {
            self.nodes[b].relations.push(back);
        }
    }

    /// The node of a mention: found by its key, or made (`m:<key>`).
    pub fn add_mention(&mut self, paper: PaperId, m: &Mention) -> usize {
        let i = match self.find(&m.name) {
            Some(i) => i,
            None => self.new_node(format!("m:{}", m.key), &m.name, None),
        };
        let seen = paper.to_string();
        self.add_name(i, &m.name, None, Some(&seen));
        let i = self.root(i);
        if let Some(s) = &m.short {
            self.nodes[i].shorts.insert(s.clone());
        }
        self.nodes[i].papers.insert(paper);
        i
    }

    /// Names a paper's sentences join or relate (design §16.4): "X, also known as Y".
    pub fn learn_from(&mut self, p: &Profile) {
        let known = self.known();
        let seen = p.paper.to_string();
        for para in &p.paragraphs {
            for (s, e) in profile::sentences(&para.text) {
                let sentence = &para.text[s..e];
                let lower = sentence.to_lowercase();
                let Some((at, len, relation)) = PHRASES
                    .iter()
                    .filter_map(|(ph, r)| find_word(&lower, ph).map(|i| (i, ph.len(), *r)))
                    .min_by_key(|(i, len, _)| (*i, std::cmp::Reverse(*len)))
                else {
                    continue;
                };
                let spans = profile::name_spans(sentence, &known);
                let left = spans.iter().filter(|s| s.end <= at).max_by_key(|s| s.end);
                let right = spans
                    .iter()
                    .filter(|s| s.start >= at + len)
                    .min_by_key(|s| s.start);
                let (Some(l), Some(r)) = (left, right) else {
                    continue;
                };
                // The names must sit next to the phrase: nothing but commas, brackets and
                // "the"/"a" between.
                let gap_l = sentence[l.end..at]
                    .trim_matches(|c: char| c == ',' || c == '(' || c.is_whitespace());
                let gap_r = sentence[at + len..r.start]
                    .trim_matches(|c: char| c == ',' || c == '(' || c == ':' || c.is_whitespace());
                let gap_r = gap_r
                    .trim_start_matches("the ")
                    .trim_start_matches("a ")
                    .trim_start_matches("an ");
                let gap_l_ok =
                    gap_l.is_empty() || ["is", "are", "method is", "which is"].contains(&gap_l);
                if !gap_l_ok || !(gap_r.is_empty() || ["the", "a", "an"].contains(&gap_r)) {
                    continue;
                }
                let li = self.find(&l.name).unwrap_or_else(|| {
                    self.new_node(format!("m:{}", key(&l.name)), &l.name, Some(&seen))
                });
                if relation == Relation::Equivalent {
                    let ri = self.find(&r.name);
                    match ri {
                        // Two pack pages stay two nodes: the sentence relates them.
                        Some(ri)
                            if self.node(ri).page.is_some() && self.node(li).page.is_some() =>
                        {
                            self.relate(li, ri, relation, sentence, &seen);
                        }
                        _ => self.add_name(li, &r.name, None, Some(&seen)),
                    }
                } else {
                    let ri = self.find(&r.name).unwrap_or_else(|| {
                        self.new_node(format!("m:{}", key(&r.name)), &r.name, Some(&seen))
                    });
                    self.relate(li, ri, relation, sentence, &seen);
                }
            }
        }
    }

    /// The contract's view of a node.
    #[must_use]
    pub fn method_node(&self, i: usize) -> MethodNode {
        let n = self.node(i);
        MethodNode {
            id: n.id.clone(),
            name: n.name.clone(),
            names: n.names.clone(),
            relations: n
                .relations
                .iter()
                .map(|r| NodeRelation {
                    relation: r.relation,
                    node: self.node(r.other).id.clone(),
                })
                .collect(),
            papers: n.papers.iter().copied().collect(),
        }
    }

    /// A paper's method uses, by its mentions.
    #[must_use]
    pub fn uses(&self, p: &Profile) -> Vec<MethodUse> {
        p.mentions
            .iter()
            .filter_map(|m| {
                let i = self.find(&m.name)?;
                Some(MethodUse {
                    node: self.node(i).id.clone(),
                    name_here: m.name.clone(),
                    page: m.page,
                    quote: m.quote.clone(),
                })
            })
            .collect()
    }

    /// How two nodes stand: the same node, or a stated relation (with its sentence).
    #[must_use]
    pub fn between(&self, a: usize, b: usize) -> Option<(Relation, Option<&Stated>)> {
        let (a, b) = (self.root(a), self.root(b));
        if a == b {
            return Some((Relation::Equivalent, None));
        }
        self.nodes[a]
            .relations
            .iter()
            .filter(|r| self.root(r.other) == b)
            .min_by_key(|r| strength(r.relation))
            .map(|r| (r.relation, Some(r)))
    }

    /// Every pair of names whose nodes are one or related, for `connections-score`
    /// (`target/connections-methods.json`). Nodes with more than `max_names` names are left out.
    #[must_use]
    pub fn name_relations(
        &self,
        max_names: usize,
    ) -> Vec<(String, String, Relation, Option<String>)> {
        let mut out = BTreeMap::new();
        for (i, n) in self.nodes() {
            if n.names.len() > max_names {
                continue;
            }
            for (x, a) in n.names.iter().enumerate() {
                for b in &n.names[x + 1..] {
                    out.entry((a.name.clone(), b.name.clone()))
                        .or_insert((Relation::Equivalent, None));
                }
            }
            for r in &n.relations {
                let o = self.node(r.other);
                if o.names.len() > max_names || self.root(r.other) == i {
                    continue;
                }
                for a in &n.names {
                    for b in &o.names {
                        out.entry((a.name.clone(), b.name.clone()))
                            .or_insert((r.relation, Some(r.quote.clone())));
                    }
                }
            }
        }
        out.into_iter()
            .map(|((a, b), (r, q))| (a, b, r, q))
            .collect()
    }
}

/// Lower is stronger.
fn strength(r: Relation) -> u8 {
    match r {
        Relation::Equivalent => 0,
        Relation::SpecialCaseOf | Relation::GeneralisationOf => 1,
        Relation::VariantOf => 2,
        Relation::SameFamily => 3,
    }
}

/// `phrase` in `lower` on word boundaries.
fn find_word(lower: &str, phrase: &str) -> Option<usize> {
    let mut from = 0;
    while let Some(p) = lower[from..].find(phrase) {
        let at = from + p;
        let before = lower[..at].chars().next_back();
        let after = lower[at + phrase.len()..].chars().next();
        if before.is_none_or(|c| !c.is_alphanumeric()) && after.is_none_or(|c| !c.is_alphanumeric())
        {
            return Some(at);
        }
        from = at + phrase.len();
    }
    None
}

#[cfg(test)]
mod tests;
