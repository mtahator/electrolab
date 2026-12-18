//! Where the works of a walk of references and citations sit (design §18.3): close in meaning
//! and in the citation graph is close in space; groups named by the words their titles share.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use ep_connections_contract::Relation;
use ep_connections_contract::work::{CiteLink, DiscoverCluster, Discovery, TopicKind, WorkKind};

use crate::map::{
    fields_cut, fields_of, generic, len, phrases, place, place_flat, readable, shared_phrases, sub,
};
use crate::names;

/// Most groups drawn.
pub const MAX_CLUSTERS: usize = 8;
/// Each kept work is linked to this many of its nearest.
pub const NEAREST: usize = 3;
/// A group of at least this many works holding more than half of a walk is cut again.
pub const SPLIT_AT: usize = 8;
/// Two works less alike than this are not linked.
pub const LINK_AT: f64 = 0.35;

/// Most characters of an abstract read to name a group by.
const SUMMARY_CHARS: usize = 600;

/// What the layout needs of one work.
#[derive(Debug, Clone, Default)]
pub struct Walked {
    /// Its title.
    pub title: String,
    /// Its abstract, when the sources gave one (to name its group by); empty otherwise.
    pub summary: String,
    /// Its meaning, a unit vector, when it was embedded.
    pub vector: Option<Vec<f32>>,
    /// The journal or meeting it appeared in, when known: never a topic (design §19.5).
    pub venue: String,
}

impl Walked {
    /// What the layout needs of a work the sources gave.
    #[must_use]
    pub fn of(
        title: &str,
        summary: Option<&str>,
        venue: Option<&str>,
        vector: Option<Vec<f32>>,
    ) -> Self {
        Self {
            title: title.to_owned(),
            summary: summary.unwrap_or_default().to_owned(),
            vector,
            venue: venue.unwrap_or_default().to_owned(),
        }
    }
}

/// Places, the group of each work, and the groups.
#[derive(Debug, Clone, Default)]
pub struct Layout {
    /// One place per work, in the unit ball.
    pub at: Vec<[f32; 3]>,
    /// One place per work on a plane, in the unit disc (design connections §17.5).
    pub flat: Vec<[f32; 2]>,
    /// The group of each work.
    pub cluster: Vec<Option<usize>>,
    /// The groups.
    pub clusters: Vec<DiscoverCluster>,
}

/// Each work with its neighbours in the walk (cited or citing), itself included.
fn neighbours(n: usize, links: &[CiteLink]) -> Vec<BTreeSet<usize>> {
    let mut out: Vec<BTreeSet<usize>> = (0..n).map(|i| BTreeSet::from([i])).collect();
    for l in links.iter().filter(|l| l.from < n && l.to < n) {
        out[l.from].insert(l.to);
        out[l.to].insert(l.from);
    }
    out
}

#[allow(clippy::cast_precision_loss)] // set sizes
fn jaccard(a: &BTreeSet<usize>, b: &BTreeSet<usize>) -> f64 {
    let both = a.intersection(b).count();
    let any = a.len() + b.len() - both;
    if any == 0 {
        0.0
    } else {
        both as f64 / any as f64
    }
}

fn cosine(a: &[f32], b: &[f32]) -> f64 {
    a.iter()
        .zip(b)
        .map(|(x, y)| f64::from(*x) * f64::from(*y))
        .sum()
}

/// How alike two works are: 0.6 × meaning + 0.4 × shared neighbours (bibliographic coupling
/// and co-citation within the walk). Without both vectors, meaning counts as 0.3.
#[must_use]
pub fn similarity(a: &Walked, b: &Walked, na: &BTreeSet<usize>, nb: &BTreeSet<usize>) -> f64 {
    let meaning = match (&a.vector, &b.vector) {
        (Some(x), Some(y)) => cosine(x, y).clamp(0.0, 1.0),
        _ => 0.3,
    };
    0.6 * meaning + 0.4 * jaccard(na, nb)
}

/// The words of a title worth naming a group by.
fn title_words(t: &str) -> BTreeSet<String> {
    names::words(t)
        .into_iter()
        .filter(|w| {
            w.len() > 2
                && !names::is_stop(w)
                && !w.chars().all(|c| c.is_ascii_digit())
                && !VENUE_WORDS.contains(&names::singular(w).as_str())
        })
        .collect()
}

/// A group's two words found in most of its titles, rare in the walk first; empty when its
/// titles share none.
#[allow(clippy::cast_precision_loss)] // counts
fn title_pair(group: &[usize], words: &[BTreeSet<String>]) -> String {
    let n = words.len().max(1) as f64;
    let mut df: HashMap<&str, usize> = HashMap::new();
    for ws in words {
        for w in ws {
            *df.entry(w.as_str()).or_default() += 1;
        }
    }
    let mut here: HashMap<&str, usize> = HashMap::new();
    for &i in group {
        for w in &words[i] {
            *here.entry(w.as_str()).or_default() += 1;
        }
    }
    let mut scored: Vec<(f64, &str)> = here
        .into_iter()
        .filter(|(_, c)| *c >= 2)
        .map(|(w, c)| (c as f64 * (1.0 + (n / df[w] as f64).ln()), w))
        .collect();
    scored.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(b.1)));
    scored
        .iter()
        .take(2)
        .map(|(_, w)| {
            let mut c = w.chars();
            c.next()
                .map_or_else(String::new, |f| f.to_uppercase().chain(c).collect())
        })
        .collect::<Vec<String>>()
        .join(" · ")
}

/// The names of groups of works (design §18.3, §17.5): for each, the phrase of their titles and
/// abstracts that most of its works share and few others, not given to a group before; else
/// the two words its titles share most; else none, and the reader names it by one of its works.
fn cluster_names(gs: &[Vec<usize>], works: &[Walked]) -> Vec<String> {
    let texts = texts_of(works);
    let titles: Vec<BTreeSet<String>> = works.iter().map(|w| title_words(&w.title)).collect();
    let mut taken: BTreeSet<String> = BTreeSet::new();
    gs.iter()
        .map(|g| {
            let name = shared_phrases(g, &texts)
                .into_iter()
                .map(|(_, s)| readable(&s))
                .find(|s| !taken.contains(&s.to_lowercase()))
                .unwrap_or_else(|| title_pair(g, &titles));
            if !name.is_empty() {
                taken.insert(name.to_lowercase());
            }
            name
        })
        .collect()
}

/// Groups with a group holding more than half the works (and at least [`SPLIT_AT`]) cut again
/// on its own, as long as that gives two groups of three or more: a few works far from the
/// rest (an odd entry of a bibliography) otherwise leave all others in one group.
fn split_large(d: &[Vec<f64>], gs: Vec<Vec<usize>>) -> Vec<Vec<usize>> {
    let n = d.len();
    let mut out = Vec::new();
    let mut todo = gs;
    while let Some(g) = todo.pop() {
        if g.len() < SPLIT_AT || g.len() * 2 <= n {
            out.push(g);
            continue;
        }
        let sub: Vec<Vec<f64>> = g
            .iter()
            .map(|&i| g.iter().map(|&j| d[i][j]).collect())
            .collect();
        let parts: Vec<Vec<usize>> = fields_cut(&sub, 3)
            .into_iter()
            .map(|p| p.into_iter().map(|k| g[k]).collect())
            .collect();
        if parts.iter().filter(|p| p.len() >= 3).count() >= 2 {
            // Each part is cut again only when it is itself more than half of all.
            out.extend(parts.iter().filter(|p| p.len() * 2 <= n).cloned());
            todo.extend(parts.into_iter().filter(|p| p.len() * 2 > n));
        } else {
            out.push(g);
        }
    }
    out.sort_by_key(|p| p.first().copied().unwrap_or(usize::MAX));
    out
}

/// Lay out a walk (design §18.3). Deterministic: the same works and links give the same places.
#[must_use]
#[allow(clippy::cast_possible_truncation)] // places fit f32
pub fn layout(works: &[Walked], links: &[CiteLink], near: &[(usize, usize, f64)]) -> Layout {
    let n = works.len();
    if n == 0 {
        return Layout::default();
    }
    let around = neighbours(n, links);
    let mut d = vec![vec![0.0; n]; n];
    for i in 0..n {
        for j in i + 1..n {
            let s = similarity(&works[i], &works[j], &around[i], &around[j]);
            let v = (1.0 - s).clamp(0.05, 1.0);
            d[i][j] = v;
            d[j][i] = v;
        }
    }
    let mut strength: HashMap<(usize, usize), f64> = HashMap::new();
    // Pulled by the links of meaning; without them, by who cites whom.
    if near.is_empty() {
        for l in links
            .iter()
            .filter(|l| l.from < n && l.to < n && l.from != l.to)
        {
            strength.insert((l.from.min(l.to), l.from.max(l.to)), 0.5);
        }
    }
    for &(a, b, s) in near.iter().filter(|(a, b, _)| *a < n && *b < n && a != b) {
        strength.insert((a.min(b), a.max(b)), s);
    }
    let placed = place(&d, &strength);
    let at: Vec<[f32; 3]> = placed
        .iter()
        .map(|p| [p[0] as f32, p[1] as f32, p[2] as f32])
        .collect();

    // Groups as on the library map: cut where they stand most apart (design §17.5).
    let mut gs: Vec<Vec<usize>> = if n < 4 {
        Vec::new()
    } else {
        split_large(&d, fields_of(&d))
            .into_iter()
            .filter(|g| g.len() >= 3)
            .collect()
    };
    gs.sort_by(|a, b| b.len().cmp(&a.len()).then(a.cmp(b)));
    gs.truncate(MAX_CLUSTERS);
    let names = cluster_names(&gs, works);
    let mut cluster = vec![None; n];
    let mut clusters = Vec::new();
    for (g, name) in gs.into_iter().zip(names) {
        #[allow(clippy::cast_precision_loss)] // group sizes
        let share = 1.0 / g.len() as f64;
        let mut c = [0.0; 3];
        for &i in &g {
            for k in 0..3 {
                c[k] += placed[i][k] * share;
            }
        }
        let radius = g
            .iter()
            .map(|&i| len(sub(placed[i], c)))
            .fold(0.0f64, f64::max)
            + 0.1;
        for &i in &g {
            cluster[i] = Some(clusters.len());
        }
        clusters.push(DiscoverCluster {
            name,
            works: g,
            centre: [c[0] as f32, c[1] as f32, c[2] as f32],
            radius: radius as f32,
        });
    }
    let flat = place_flat(&d, &cluster)
        .into_iter()
        .map(|p| [p[0] as f32, p[1] as f32])
        .collect();
    Layout {
        at,
        flat,
        cluster,
        clusters,
    }
}

/// A walk kept by an earlier version, brought up to date: places on the flat view from its
/// places in the ball (its groups kept together) when it has none, and its groups named anew
/// from its works' titles and abstracts (design §17.5).
#[allow(clippy::cast_possible_truncation)] // places fit f32
pub fn refresh(d: &mut Discovery) {
    let n = d.works.len();
    if n >= 2 && d.works.iter().all(|w| w.flat == [0.0, 0.0]) {
        let at: Vec<[f64; 3]> = d.works.iter().map(|w| w.at.map(f64::from)).collect();
        let mut dist = vec![vec![0.0; n]; n];
        let mut most = 0.0f64;
        for i in 0..n {
            for j in i + 1..n {
                let v = len(sub(at[i], at[j]));
                dist[i][j] = v;
                dist[j][i] = v;
                most = most.max(v);
            }
        }
        if most > 0.0 {
            for row in &mut dist {
                for v in row.iter_mut() {
                    *v /= most;
                }
            }
        }
        let cluster: Vec<Option<usize>> = d.works.iter().map(|w| w.cluster).collect();
        for (w, p) in d.works.iter_mut().zip(place_flat(&dist, &cluster)) {
            w.flat = [p[0] as f32, p[1] as f32];
        }
    }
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
    let gs: Vec<Vec<usize>> = d.clusters.iter().map(|c| c.works.clone()).collect();
    for (c, name) in d.clusters.iter_mut().zip(cluster_names(&gs, &works)) {
        c.name = name;
    }
    for (w, p) in d.works.iter_mut().zip(work_phrases(&works)) {
        w.phrases = p;
    }
}

/// Most phrases told of one work.
pub const MOST_PHRASES: usize = 6;

/// Words that name no method or topic on their own, nor begin or end one ("strategies applied",
/// "beyond"): left out of what a work or a link is told by.
const NOT_TOPIC: [&str; 30] = [
    "applied",
    "approach",
    "based",
    "beyond",
    "case",
    "challenge",
    "efficient",
    "experimental",
    "first",
    "high",
    "improved",
    "large",
    "long",
    "low",
    "new",
    "novel",
    "real",
    "review",
    "short",
    "simple",
    "small",
    "study",
    "survey",
    "theoretical",
    "theory",
    "toward",
    "towards",
    "use",
    "using",
    "via",
];

/// Whether a phrase (as a key) begins or ends with a word that names nothing, or is one.
fn says_nothing(key: &str) -> bool {
    let w: Vec<&str> = key.split(' ').collect();
    let none = |x: Option<&&str>| x.is_some_and(|x| NOT_TOPIC.contains(x));
    none(w.first()) || none(w.last())
}

/// The key a topic is counted by: its words lower case and in the singular ("Buildings" and
/// "building" are one topic).
#[must_use]
pub fn topic_key(name: &str) -> String {
    names::words(name)
        .iter()
        .map(|w| names::singular(w))
        .collect::<Vec<_>>()
        .join(" ")
}

/// Words of where a work appeared, not of what it is about: a title read from a reference
/// entry may hold its journal ("AIAA Journal", "J. Fluid Mech."), and no topic is made of them.
const VENUE_WORDS: [&str; 34] = [
    "journal",
    "proceeding",
    "conference",
    "transaction",
    "letter",
    "annual",
    "international",
    "symposium",
    "workshop",
    "meeting",
    "congress",
    "bulletin",
    "magazine",
    "press",
    "university",
    "volume",
    "aiaa",
    "asme",
    "ieee",
    "siam",
    "acm",
    "aip",
    "elsevier",
    "springer",
    "wiley",
    "arxiv",
    "preprint",
    "mech",
    "phys",
    "math",
    "appl",
    "comput",
    "numer",
    "edition",
];

/// The phrases of each work's title and abstract, as `(key, as written)`, without the phrases
/// that name a journal: one with a word of [`VENUE_WORDS`], or one held in the venue of a work
/// of the walk.
fn texts_of(works: &[Walked]) -> Vec<BTreeMap<String, String>> {
    let venues: Vec<String> = works
        .iter()
        .map(|w| format!(" {} ", topic_key(&w.venue)))
        .filter(|v| v.trim().contains(' '))
        .collect();
    let venue = |k: &str| {
        k.split(' ').any(|w| VENUE_WORDS.contains(&w))
            || (k.contains(' ') && venues.iter().any(|v| v.contains(&format!(" {k} "))))
    };
    works
        .iter()
        .map(|w| {
            let mut t = phrases(&w.title);
            let summary: String = w.summary.chars().take(SUMMARY_CHARS).collect();
            for (k, s) in phrases(&summary) {
                t.entry(k).or_insert(s);
            }
            t.retain(|k, _| !venue(k));
            t
        })
        .collect()
}

/// A method or an equation a work names (design §19.5).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Concept {
    /// What it is.
    pub kind: TopicKind,
    /// The node it belongs to: a method node of the built-in registry, or an equation family.
    pub node: String,
    /// Its usual name.
    pub name: String,
    /// The name the work uses.
    pub written: String,
}

/// The built-in registry (the names and relations known without a pack), made once.
fn known() -> &'static crate::registry::Registry {
    static REG: std::sync::OnceLock<crate::registry::Registry> = std::sync::OnceLock::new();
    REG.get_or_init(|| {
        let mut r = crate::registry::Registry::new();
        r.add_seed();
        r
    })
}

/// Every known name as its words in the singular with a space on each side, with its node, the
/// longest first.
fn known_names() -> &'static [(String, usize, String)] {
    static NAMES: std::sync::OnceLock<Vec<(String, usize, String)>> = std::sync::OnceLock::new();
    NAMES.get_or_init(|| {
        let mut v: Vec<(String, usize, String)> = known()
            .nodes()
            .flat_map(|(i, n)| {
                n.names
                    .iter()
                    .map(move |nm| (format!(" {} ", topic_key(&nm.name)), i, nm.name.clone()))
            })
            // One word names a method only when it is long ("kriging", "backpropagation").
            .filter(|(k, _, _)| k.trim().contains(' ') || k.trim().chars().count() >= 7)
            .collect();
        v.sort_by(|a, b| b.0.len().cmp(&a.0.len()).then(a.0.cmp(&b.0)));
        v
    })
}

/// The methods and equations each work names in its title and abstract (design §19.5): the
/// names the engine knows without a pack, their abbreviations as titles write them, and the
/// equations a text names. A name held in a longer one found is not counted again.
#[must_use]
pub fn concepts(works: &[Walked]) -> Vec<Vec<Concept>> {
    let reg = known();
    works
        .iter()
        .map(|w| {
            let summary: String = w.summary.chars().take(SUMMARY_CHARS * 2).collect();
            let text = format!("{}. {summary}", w.title);
            let spaced = format!(" {} ", topic_key(&text));
            let mut out: Vec<Concept> = Vec::new();
            let mut found: Vec<&str> = Vec::new();
            let add = |node: usize, written: &str, out: &mut Vec<Concept>| {
                let id = reg.node(node).id.clone();
                if !out.iter().any(|c| c.node == id) {
                    out.push(Concept {
                        kind: TopicKind::Method,
                        node: id,
                        name: readable(&reg.node(node).name),
                        written: written.to_owned(),
                    });
                }
            };
            for (k, node, name) in known_names() {
                if spaced.contains(k.as_str()) && !found.iter().any(|f| f.contains(k.as_str())) {
                    found.push(k.as_str());
                    add(*node, name, &mut out);
                }
            }
            for (short, name) in crate::seed::SHORT {
                let whole = text
                    .split(|c: char| !c.is_alphanumeric())
                    .any(|t| t == *short);
                if whole && let Some(node) = reg.find(name) {
                    add(node, short, &mut out);
                }
            }
            for (name, latex) in crate::profile::named_in(&text) {
                let Ok(sig) = crate::signature::sign(latex) else {
                    continue;
                };
                let family = crate::profile::family_name(sig.family);
                let id = format!("equation:{family}");
                if !out.iter().any(|c| c.node == id) {
                    out.push(Concept {
                        kind: TopicKind::Equation,
                        node: id,
                        name: crate::profile::equation_title(family),
                        written: crate::profile::shown_name(name),
                    });
                }
            }
            out
        })
        .collect()
}

/// What a link is about.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct About {
    /// The method, the equation or the phrase.
    pub name: String,
    /// What kind of thing it is.
    pub kind: TopicKind,
    /// How the first work names it, when the two differ.
    pub a: Option<String>,
    /// How the second work names it.
    pub b: Option<String>,
    /// For two related methods: how the first's stands to the second's.
    pub relation: Option<Relation>,
}

/// The method or equation two works both name, or two related methods (design §19.5): the one
/// fewest works of the walk name, the same method before two related ones.
#[allow(clippy::cast_precision_loss)] // work counts
fn shared_concept(
    first: &[Concept],
    second: &[Concept],
    df: &HashMap<&str, usize>,
    works: usize,
) -> Option<About> {
    let reg = known();
    let rare = |c: &Concept| {
        1.0 + (works as f64 / df.get(c.node.as_str()).copied().unwrap_or(1) as f64).ln()
    };
    let mut best: Option<(f64, About)> = None;
    for x in first {
        for y in second {
            let (weight, relation) = if x.node == y.node {
                (1.0, None)
            } else if x.kind == TopicKind::Method && y.kind == TopicKind::Method {
                let (Some(one), Some(other)) = (reg.by_id(&x.node), reg.by_id(&y.node)) else {
                    continue;
                };
                match reg.between(one, other) {
                    Some((Relation::SameFamily, _)) => (0.4, Some(Relation::SameFamily)),
                    Some((stated, _)) => (0.6, Some(stated)),
                    None => continue,
                }
            } else {
                continue;
            };
            let score = weight * rare(x).min(rare(y));
            if best.as_ref().is_none_or(|(top, _)| score > *top) {
                let differ = relation.is_some() || topic_key(&x.written) != topic_key(&y.written);
                best = Some((
                    score,
                    About {
                        name: x.name.clone(),
                        kind: x.kind,
                        a: differ.then(|| x.written.clone()),
                        b: differ.then(|| y.written.clone()),
                        relation,
                    },
                ));
            }
        }
    }
    best.map(|(_, about)| about)
}

/// Whether one phrase holds the other as whole words ("predictive control" in "model
/// predictive control").
fn holds(a: &str, b: &str) -> bool {
    format!(" {a} ").contains(&format!(" {b} ")) || format!(" {b} ").contains(&format!(" {a} "))
}

/// Two phrases that run into each other ("physics informed neural", "informed neural
/// network") as one ("physics informed neural network"): `(key, as written)` when the end of one
/// is the start of the other by two words or more, at most four words in all.
fn joined(a: (&str, &str), b: (&str, &str)) -> Option<(String, String)> {
    let run = |x: (&str, &str), y: (&str, &str)| -> Option<(String, String)> {
        let (xk, xs): (Vec<&str>, Vec<&str>) = (x.0.split(' ').collect(), x.1.split(' ').collect());
        let (yk, ys): (Vec<&str>, Vec<&str>) = (y.0.split(' ').collect(), y.1.split(' ').collect());
        if xk.len() != xs.len() || yk.len() != ys.len() {
            return None;
        }
        let most = xk.len().min(yk.len()).saturating_sub(1);
        (2..=most).rev().find_map(|ov| {
            (xk[xk.len() - ov..] == yk[..ov] && xk.len() + yk.len() - ov <= 4).then(|| {
                let key = [&xk[..], &yk[ov..]].concat().join(" ");
                let shown = [&xs[..], &ys[ov..]].concat().join(" ");
                (key, shown)
            })
        })
    };
    run(a, b).or_else(|| run(b, a))
}

/// The phrases of each work that other works of the walk use too, the most telling first, at
/// most [`MOST_PHRASES`] (design §18.8): a phrase used by few works of the walk tells more than
/// one used by most, a phrase of two words more than a word, of three more again; a phrase held
/// in one already told is left out, and so are generic ones.
#[must_use]
#[allow(clippy::cast_precision_loss)] // work counts
pub fn work_phrases(works: &[Walked]) -> Vec<Vec<String>> {
    let texts = texts_of(works);
    let n = texts.len();
    let mut df: HashMap<&str, usize> = HashMap::new();
    for t in &texts {
        for k in t.keys() {
            *df.entry(k.as_str()).or_default() += 1;
        }
    }
    // Used by nearly every work: says nothing of one.
    let most = (n * 3).div_ceil(5).max(2);
    texts
        .iter()
        .map(|t| {
            let mut scored: Vec<(f64, &str, &str)> = t
                .iter()
                .filter(|(k, _)| {
                    let c = df.get(k.as_str()).copied().unwrap_or(0);
                    c >= 2 && c <= most && !generic(k)
                })
                .map(|(k, s)| {
                    let weight = match k.matches(' ').count() {
                        0 => 1.0,
                        1 => 1.6,
                        _ => 2.0,
                    };
                    let c = df.get(k.as_str()).copied().unwrap_or(1) as f64;
                    (weight * (1.0 + (n as f64 / c).ln()), k.as_str(), s.as_str())
                })
                .collect();
            scored.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(b.1)));
            let mut told: Vec<(String, String)> = Vec::new();
            for (_, k, s) in scored {
                if told.len() >= MOST_PHRASES {
                    break;
                }
                // A word alone tells little: only a long one, and only while few phrases are told.
                let longer = told.iter().filter(|(x, _)| x.contains(' ')).count();
                if says_nothing(k) || (!k.contains(' ') && (k.chars().count() < 5 || longer >= 3)) {
                    continue;
                }
                if told.iter().any(|(x, _)| holds(x, k)) {
                    continue;
                }
                if let Some((at, j)) = told
                    .iter()
                    .enumerate()
                    .find_map(|(at, (x, y))| joined((x, y), (k, s)).map(|j| (at, j)))
                {
                    told[at] = j;
                    continue;
                }
                told.push((k.to_owned(), s.to_owned()));
            }
            told.into_iter()
                .map(|(_, s)| readable(&s))
                .collect::<Vec<String>>()
        })
        .zip(concepts(works))
        .map(|(phrases, named)| {
            // The methods and equations a work names come first; a phrase one of them holds
            // (or that holds one) is not told again.
            let mut out: Vec<String> = named.into_iter().take(3).map(|c| c.name).collect();
            for p in phrases {
                if out.len() >= MOST_PHRASES {
                    break;
                }
                if !out.iter().any(|o| holds(&topic_key(o), &topic_key(&p))) {
                    out.push(p);
                }
            }
            out
        })
        .collect()
}

/// What each link is about (design §18.8, §19.5): a method or an equation both works name
/// (or two related methods); else the phrase both use and few others of the walk do; `None`
/// when they share none. `pairs` are works' indexes. A journal's name is never a topic.
#[must_use]
pub fn link_topics(works: &[Walked], pairs: &[(usize, usize)]) -> Vec<Option<About>> {
    let texts = texts_of(works);
    let named = concepts(works);
    let mut df: HashMap<&str, usize> = HashMap::new();
    for cs in &named {
        for c in cs {
            *df.entry(c.node.as_str()).or_default() += 1;
        }
    }
    let phrase = |name: String| About {
        name,
        kind: TopicKind::Phrase,
        a: None,
        b: None,
        relation: None,
    };
    pairs
        .iter()
        .map(|&(a, b)| {
            if a >= texts.len() || b >= texts.len() || a == b {
                return None;
            }
            if let Some(c) = shared_concept(&named[a], &named[b], &df, works.len()) {
                return Some(c);
            }
            // The best phrase both share, run on into others both share ("physics informed
            // neural" and "informed neural network").
            // A phrase of two words or more first; without one, the two most telling long
            // words both use ("Buildings · Control"), as one word alone tells little.
            let shared: Vec<(String, String)> = shared_phrases(&[a, b], &texts)
                .into_iter()
                .map(|(_, s)| (topic_key(&s), s))
                .filter(|(k, _)| !k.is_empty() && !says_nothing(k))
                .collect();
            let Some(first) = shared.iter().find(|(k, _)| k.contains(' ')) else {
                let mut pair: Vec<String> = shared
                    .iter()
                    .filter(|(k, _)| k.chars().count() >= 5)
                    .take(2)
                    .map(|(_, s)| {
                        // Lower case, but for a name in capitals ("LES").
                        let r = readable(s);
                        if r.chars().any(char::is_lowercase) {
                            r.to_lowercase()
                        } else {
                            r
                        }
                    })
                    .collect();
                pair.sort();
                return (!pair.is_empty()).then(|| phrase(pair.join(" · ")));
            };
            let mut best = first.clone();
            for (k, other) in &shared {
                if let Some(j) = joined((&best.0, &best.1), (k, other)) {
                    best = j;
                }
            }
            Some(phrase(readable(&best.1)))
        })
        .collect()
}

/// A walk narrowed to its most meaningful works (design §18.7).
#[derive(Debug, Clone, Default)]
pub struct Arranged {
    /// The works kept, as indexes into the walk; the paper (index 0) first, then the most alike.
    pub kept: Vec<usize>,
    /// How alike each kept work is to the paper, in the order of `kept`.
    pub to_paper: Vec<f64>,
    /// Who cites whom among the kept, in kept indexes.
    pub links: Vec<CiteLink>,
    /// Each kept work with its nearest, in kept indexes: (a, b, similarity), a < b.
    pub near: Vec<(usize, usize, f64)>,
    /// Places and groups, in kept indexes.
    pub layout: Layout,
}

/// Keep the paper and the `keep` works most alike to it, link each to its nearest, lay them out.
#[must_use]
pub fn arrange(works: &[Walked], links: &[CiteLink], keep: usize) -> Arranged {
    let n = works.len();
    if n == 0 {
        return Arranged::default();
    }
    let around = neighbours(n, links);
    let to0: Vec<f64> = (0..n)
        .map(|i| {
            if i == 0 {
                1.0
            } else {
                similarity(&works[0], &works[i], &around[0], &around[i])
            }
        })
        .collect();
    let mut order: Vec<usize> = (1..n).collect();
    order.sort_by(|a, b| to0[*b].total_cmp(&to0[*a]).then(a.cmp(b)));
    order.truncate(keep);
    let mut kept = vec![0];
    kept.extend(order);
    let at: HashMap<usize, usize> = kept.iter().enumerate().map(|(k, i)| (*i, k)).collect();
    let kept_links: Vec<CiteLink> = links
        .iter()
        .filter_map(|l| {
            Some(CiteLink {
                from: *at.get(&l.from)?,
                to: *at.get(&l.to)?,
            })
        })
        .collect();
    let m = kept.len();
    let mut pairs: BTreeSet<(usize, usize)> = BTreeSet::new();
    let mut near = Vec::new();
    for a in 0..m {
        let mut best: Vec<(f64, usize)> = (0..m)
            .filter(|b| *b != a)
            .map(|b| {
                (
                    similarity(
                        &works[kept[a]],
                        &works[kept[b]],
                        &around[kept[a]],
                        &around[kept[b]],
                    ),
                    b,
                )
            })
            .filter(|(s, _)| *s >= LINK_AT)
            .collect();
        best.sort_by(|x, y| y.0.total_cmp(&x.0).then(x.1.cmp(&y.1)));
        for (s, b) in best.into_iter().take(NEAREST) {
            if pairs.insert((a.min(b), a.max(b))) {
                near.push((a.min(b), a.max(b), s));
            }
        }
    }
    let kept_works: Vec<Walked> = kept.iter().map(|i| works[*i].clone()).collect();
    let layout = layout(&kept_works, &kept_links, &near);
    Arranged {
        to_paper: kept.iter().map(|i| to0[*i]).collect(),
        kept,
        links: kept_links,
        near,
        layout,
    }
}

/// Words that say what kind of work it is, as word beginnings (design §18.7).
const KIND_CUES: [(WorkKind, &[&str]); 6] = [
    (
        WorkKind::Simulation,
        &[
            "simulat",
            "numerical",
            "computational",
            "cfd ",
            "les ",
            "dns ",
            "rans ",
            "solver",
            "finite element",
            "finite volume",
            "finite difference",
            "discreti",
            "mesh",
            "monte carlo",
            "large eddy",
            "direct numerical",
        ],
    ),
    (
        WorkKind::Experimental,
        &[
            "experiment",
            "measurement",
            "measured",
            "wind tunnel",
            "laboratory",
            "piv ",
            "hot wire",
            "test rig",
            "specimen",
            "water tunnel",
            "flume",
            "trial",
        ],
    ),
    (
        WorkKind::Theoretical,
        &[
            "theory",
            "theoretical",
            "analytical",
            "analytic",
            "proof",
            "theorem",
            "asymptotic",
            "closed form",
            "derivation",
            "lemma",
            "stability analysis",
        ],
    ),
    (
        WorkKind::Review,
        &[
            "review",
            "survey",
            "overview",
            "state of the art",
            "perspective",
            "meta analys",
            "synthesis",
            "tutorial",
            "revisited",
        ],
    ),
    (
        WorkKind::Field,
        &[
            "field study",
            "field data",
            "field measurement",
            "field experiment",
            "observation",
            "observed",
            "inventor",
            "in situ",
            "remote sensing",
            "satellite",
            "monitoring",
            "census",
            "plots",
        ],
    ),
    (
        WorkKind::Data,
        &[
            "dataset",
            "data set",
            "database",
            "software",
            "toolkit",
            "toolbox",
            "open source",
            "package",
            "benchmark",
            "library for",
            "platform",
        ],
    ),
];

/// Sentences describing each kind, in the order of `KIND_CUES`, for comparing meanings.
pub const KIND_SENTENCES: [&str; 6] = [
    "A numerical simulation study using computational models, solvers and meshes.",
    "An experimental study with laboratory measurements, a wind tunnel or test specimens.",
    "A theoretical study with analytical derivations, proofs and closed-form results.",
    "A review article surveying and summarising the literature of a field.",
    "A field study with observations, monitoring, inventories or remote sensing data.",
    "A dataset, a software package or a tool made available to others.",
];

fn count_cue(padded: &str, cue: &str) -> usize {
    padded.matches(&format!(" {cue}")).count()
}

/// The kind of a work from its title and abstract; `meaning` is the cosine of the work with each
/// of `KIND_SENTENCES`, when there is a model.
#[must_use]
#[allow(clippy::cast_precision_loss)] // counts
pub fn work_kind(title: &str, abstract_text: &str, meaning: Option<&[f64]>) -> WorkKind {
    let t = format!(" {} ", names::words(title).join(" "));
    let a = format!(" {} ", names::words(abstract_text).join(" "));
    let mut scores: Vec<f64> = KIND_CUES
        .iter()
        .map(|(_, cues)| {
            cues.iter()
                .map(|c| 2.0 * count_cue(&t, c) as f64 + count_cue(&a, c).min(4) as f64)
                .sum()
        })
        .collect();
    if let Some(m) = meaning.filter(|m| m.len() == scores.len()) {
        #[allow(clippy::cast_precision_loss)] // six kinds
        let mean = m.iter().sum::<f64>() / m.len() as f64;
        for (s, c) in scores.iter_mut().zip(m) {
            *s += 12.0 * (c - mean);
        }
    }
    let (best, score) =
        scores.iter().enumerate().fold(
            (0, f64::MIN),
            |b, (i, s)| if *s > b.1 { (i, *s) } else { b },
        );
    if score >= 1.0 {
        KIND_CUES[best].0
    } else {
        WorkKind::Other
    }
}

/// The key two records of one work share: its DOI, else its arXiv id, else its OpenAlex id,
/// else its title's words.
#[must_use]
pub fn work_key(
    doi: Option<&str>,
    arxiv: Option<&str>,
    openalex: Option<&str>,
    title: &str,
) -> String {
    if let Some(d) = doi.filter(|d| !d.is_empty()) {
        return format!("doi:{}", d.trim().to_lowercase());
    }
    if let Some(a) = arxiv.filter(|a| !a.is_empty()) {
        let a = a.trim().to_lowercase();
        let a = a.split('v').next().unwrap_or(&a).to_string();
        return format!("arxiv:{a}");
    }
    if let Some(o) = openalex.filter(|o| !o.is_empty()) {
        return format!("openalex:{}", o.trim().to_lowercase());
    }
    format!("title:{}", names::words(title).join(" "))
}

#[cfg(test)]
mod tests;
