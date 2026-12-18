//! Channels, fusion and edge types (design §10, §16.7, E8). Pure: profiles and the registry in,
//! typed edges with evidence out.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use ep_connections_contract::profile::{EquationFrom, ParagraphRole, Profile, ProfileEquation};
use ep_connections_contract::{
    Channel, ChannelScore, Edge, EdgeKind, Evidence, EvidenceSource, PaperId, Relation, Shared,
    Side,
};

use crate::names;
use crate::registry::Registry;
use crate::signature::{self, How};

/// Papers kept per paper by meaning (mutual top-k, design §10.2).
pub const TOP_K: usize = 10;
/// The version of the fusion rules (edges are made again when it changes).
pub const FUSE_VERSION: u32 = 2;

/// The equation channel between two papers: the best match and its two equations.
#[derive(Clone, Debug)]
pub struct EquationHit<'a> {
    /// 0–1.
    pub score: f64,
    /// How they match.
    pub how: How,
    /// The family they meet in.
    pub family: &'static str,
    /// A's equation.
    pub a: &'a ProfileEquation,
    /// B's equation.
    pub b: &'a ProfileEquation,
}

/// The best equation match of two papers (design §16.7): exact 1, reduction 0.8, family 0.6;
/// a named equation counts 0.8 of that (on each side).
#[must_use]
pub fn equation<'a>(a: &'a Profile, b: &'a Profile) -> Option<EquationHit<'a>> {
    let mut best: Option<EquationHit<'a>> = None;
    for x in &a.equations {
        let Ok(sx) = signature::sign(&x.latex_for_sign()) else {
            continue;
        };
        for y in &b.equations {
            let Ok(sy) = signature::sign(&y.latex_for_sign()) else {
                continue;
            };
            let Some(m) = signature::compare(&sx, &sy) else {
                continue;
            };
            let mut score = match &m.how {
                How::Exact => 1.0,
                // Each special case taken makes the match weaker: through enough of them,
                // every elliptic equation meets Laplace's.
                How::Reduced { a: ra, b: rb } => match ra.len() + rb.len() {
                    0 | 1 => 0.8,
                    2 => 0.6,
                    _ => 0.4,
                },
                How::Family => 0.5,
            };
            for e in [x, y] {
                if e.from == EquationFrom::Named {
                    score *= 0.8;
                }
            }
            score *= central(a, x).min(central(b, y));
            if matches!(m.family, signature::Family::Unknown) {
                score *= 0.5;
            }
            if best.as_ref().is_none_or(|b| score > b.score) {
                best = Some(EquationHit {
                    score,
                    how: m.how,
                    family: crate::profile::family_name(m.family),
                    a: x,
                    b: y,
                });
            }
        }
    }
    best
}

/// How much an equation is the paper's own problem (design §16.7): named or given again,
/// in the method or the abstract; a paper that lists many equations (a benchmark of
/// several PDEs) holds each one less.
pub(crate) fn central(p: &Profile, e: &ProfileEquation) -> f64 {
    let role = match e.role {
        ParagraphRole::Method | ParagraphRole::Abstract => 1.0,
        ParagraphRole::Data | ParagraphRole::Results | ParagraphRole::Conclusion => 0.8,
        ParagraphRole::Introduction | ParagraphRole::Discussion | ParagraphRole::Other => 0.7,
        ParagraphRole::Background => 0.4,
    };
    let times = (f64::from(e.count.min(3)) / 3.0).max(0.34);
    let families: BTreeSet<&str> = p
        .equations
        .iter()
        .map(|x| x.family.as_str())
        .filter(|f| *f != "unknown")
        .collect();
    let many = if families.len() >= 4 { 0.6 } else { 1.0 };
    (role * times * many).min(1.0)
}

/// What the profile equation is signed from.
trait SignText {
    fn latex_for_sign(&self) -> String;
}

impl SignText for ProfileEquation {
    fn latex_for_sign(&self) -> String {
        match self.from {
            EquationFrom::Text => crate::profile::equation_part(&self.latex),
            _ => self.latex.clone(),
        }
    }
}

/// A paper's method nodes, with the mention that names each.
fn nodes_of<'a>(
    p: &'a Profile,
    reg: &Registry,
) -> BTreeMap<usize, &'a ep_connections_contract::profile::Mention> {
    let mut out = BTreeMap::new();
    for m in &p.mentions {
        if let Some(i) = reg.find(&m.name) {
            out.entry(i).or_insert(m);
        }
    }
    out
}

/// The method channel's best shared node of two papers.
#[derive(Clone, Debug)]
pub struct MethodHit<'a> {
    /// 0–1.
    pub score: f64,
    /// The node in A, and in B (the same, or related).
    pub nodes: (usize, usize),
    /// How B's node stands to A's.
    pub relation: Relation,
    /// The mentions.
    pub a: &'a ep_connections_contract::profile::Mention,
    /// B's mention.
    pub b: &'a ep_connections_contract::profile::Mention,
    /// The sentence that relates the nodes, when they are two.
    pub stated: Option<String>,
    /// That sentence is one the engine knows without a pack ([`crate::seed`]).
    pub known: bool,
}

/// How much a mention is the paper's own method (method sections and repeated names count more).
fn weight(m: &ep_connections_contract::profile::Mention) -> f64 {
    let role = match m.role {
        ParagraphRole::Method | ParagraphRole::Abstract => 1.0,
        ParagraphRole::Data | ParagraphRole::Results | ParagraphRole::Conclusion => 0.8,
        ParagraphRole::Discussion | ParagraphRole::Other => 0.6,
        ParagraphRole::Introduction => 0.5,
        ParagraphRole::Background => 0.3,
    };
    let times = (f64::from(m.count.min(10)) / 10.0).mul_add(0.5, 0.5);
    role * times
}

/// Is the method the paper's own: named in its title, or eight times and more.
fn own(p: &Profile, m: &ep_connections_contract::profile::Mention) -> bool {
    // Every word singular on both sides ("physics" stays comparable however it is cut).
    let flat = |t: &str| {
        let w: Vec<String> = names::words(t).iter().map(|w| names::singular(w)).collect();
        format!(" {} ", w.join(" "))
    };
    let title = p.title.as_deref().map(flat).unwrap_or_default();
    m.count >= 8 || (!m.key.is_empty() && title.contains(&flat(&m.key)))
}

/// The method channel's best hit (see [`methods`]).
#[must_use]
pub fn method<'a>(
    a: &'a Profile,
    b: &'a Profile,
    reg: &Registry,
    df: &HashMap<usize, usize, impl std::hash::BuildHasher>,
    papers: usize,
) -> Option<MethodHit<'a>> {
    methods(a, b, reg, df, papers).into_iter().next()
}

/// The method channel (design §16.7): shared nodes (or related ones), weighted by how rare the
/// node is among the papers (`df`) and how much each paper uses it; the strongest first.
#[must_use]
pub fn methods<'a>(
    a: &'a Profile,
    b: &'a Profile,
    reg: &Registry,
    df: &HashMap<usize, usize, impl std::hash::BuildHasher>,
    papers: usize,
) -> Vec<MethodHit<'a>> {
    let na = nodes_of(a, reg);
    let nb = nodes_of(b, reg);
    let idf = |i: &usize| {
        let d = df.get(i).copied().unwrap_or(1).max(1);
        #[allow(clippy::cast_precision_loss)] // paper counts
        let x = ((papers.max(2) as f64) / d as f64).ln() / (papers.max(2) as f64).ln();
        x.clamp(0.2, 1.0)
    };
    let mut hits: Vec<MethodHit<'a>> = Vec::new();
    for (ia, ma) in &na {
        for (ib, mb) in &nb {
            let Some((relation, stated)) = reg.between(*ia, *ib) else {
                continue;
            };
            let rel = match relation {
                Relation::Equivalent => 1.0,
                Relation::SpecialCaseOf | Relation::GeneralisationOf => 0.8,
                Relation::VariantOf => 0.7,
                Relation::SameFamily => 0.4,
            };
            // A method that is each paper's own (in its title, or named again and again) joins
            // them however common it is in the library; otherwise rare methods count more.
            let mut score = if own(a, ma) && own(b, mb) {
                rel * 0.75
            } else {
                rel * idf(ia).min(idf(ib)) * weight(ma).min(weight(mb))
            };
            // One word with no abbreviation ("combustion", "regression") is more often a topic
            // than a method: it counts half.
            if [ma, mb]
                .iter()
                .all(|m| !m.key.contains(' ') && m.short.is_none())
            {
                score *= 0.5;
            }
            hits.push(MethodHit {
                score,
                nodes: (*ia, *ib),
                relation,
                a: ma,
                b: mb,
                stated: stated.map(|s| s.quote.clone()),
                known: stated.is_some_and(|s| s.seen_in == crate::seed::SEEN_IN),
            });
        }
    }
    // The strongest first; among equals the earlier nodes, as before.
    hits.sort_by(|x, y| {
        y.score
            .total_cmp(&x.score)
            .then_with(|| x.nodes.cmp(&y.nodes))
    });
    hits
}

/// How an equation reads on one side of a link: the name the paper gives it, else the
/// equation as written (cut to a line).
fn equation_as_written(e: &ProfileEquation) -> String {
    if e.from == EquationFrom::Named
        && let Some((name, _)) = crate::profile::named_in(&e.quote)
            .into_iter()
            .find(|(_, latex)| *latex == e.latex)
    {
        return crate::profile::shown_name(name);
    }
    let text = if e.from == EquationFrom::Text {
        crate::profile::equation_part(&e.quote)
    } else {
        e.latex.clone()
    };
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if text.chars().count() > 90 {
        format!("{}…", text.chars().take(89).collect::<String>())
    } else {
        text
    }
}

/// At most this many shared methods and this many shared terms are told on one edge.
const MOST_SHARED: usize = 6;

/// What two papers share (design §19.1): the equation they meet in, their shared methods, a
/// citation or shared references, the rare terms of both texts, and their closest sections.
/// Equations and methods come first, the strongest first.
#[allow(clippy::too_many_arguments)] // one edge's channels, each computed by the caller
#[allow(clippy::too_many_lines)] // one list, channel by channel
fn shared_of(
    a: &Profile,
    b: &Profile,
    reg: &Registry,
    eq: Option<&EquationHit<'_>>,
    hits: &[MethodHit<'_>],
    terms: &[(f64, String)],
    src: &(f64, Vec<String>, bool),
    close: Option<(f64, usize, usize)>,
) -> Vec<Shared> {
    let round = |x: f64| (x * 1000.0).round() / 1000.0;
    let blank = |channel, name: String, score: f64| Shared {
        channel,
        name,
        a: None,
        b: None,
        relation: None,
        steps: Vec::new(),
        cites: false,
        count: 0,
        score: round(score),
    };
    let mut out = Vec::new();
    // Two forms that meet only after two special cases are told only when the papers dwell on
    // them.
    let far = |e: &&EquationHit<'_>| match &e.how {
        How::Reduced { a, b } => a.len() + b.len() >= 2,
        _ => false,
    };
    if let Some(e) = eq.filter(|e| e.score >= if far(e) { 0.32 } else { 0.25 }) {
        let (relation, steps) = match &e.how {
            How::Exact => (None, Vec::new()),
            How::Reduced { a: ra, b: rb } => {
                let mut steps: Vec<String> = Vec::new();
                for r in ra.iter().chain(rb) {
                    let w = r.words().to_owned();
                    if !steps.contains(&w) {
                        steps.push(w);
                    }
                }
                // How A's equation stands to B's: the one that must be reduced is the general one.
                let rel = match (ra.is_empty(), rb.is_empty()) {
                    (false, true) => Relation::GeneralisationOf,
                    (true, false) => Relation::SpecialCaseOf,
                    _ => Relation::VariantOf,
                };
                (Some(rel), steps)
            }
            How::Family => (Some(Relation::SameFamily), Vec::new()),
        };
        let name = crate::profile::equation_title(e.family);
        // A paper that only names the equation by its usual name adds nothing to say.
        let said = |x: &ProfileEquation| {
            Some(equation_as_written(x)).filter(|w| names::key(w) != names::key(&name))
        };
        out.push(Shared {
            a: said(e.a),
            b: said(e.b),
            relation,
            steps,
            ..blank(Channel::Equation, name, e.score)
        });
    }
    let mut seen = BTreeSet::new();
    for h in hits.iter().filter(|h| h.score >= 0.12) {
        if seen.len() >= MOST_SHARED {
            break;
        }
        let node = reg.node(h.nodes.0);
        let two = h.nodes.0 != h.nodes.1;
        let name = shown(&node.name);
        if !telling_method(&name)
            || (two && !telling_method(&h.b.name))
            || !seen.insert(names::key(&name))
        {
            continue;
        }
        // Each paper's own name is told when the two differ, or differ from the node's.
        let differ = two
            || h.a.key != h.b.key
            || names::key(&h.a.name) != names::key(&name)
            || names::key(&h.b.name) != names::key(&name);
        out.push(Shared {
            a: differ.then(|| shown(&h.a.name)),
            b: differ.then(|| shown(&h.b.name)),
            relation: two.then_some(h.relation),
            ..blank(Channel::Method, name, h.score)
        });
    }
    // Equations and methods together, the strongest first.
    out.sort_by(|x, y| y.score.total_cmp(&x.score));
    let (s, both, cites) = src;
    if *s > 0.0 {
        out.push(Shared {
            cites: *cites,
            count: u32::try_from(both.len()).unwrap_or(u32::MAX),
            ..blank(Channel::Sources, String::new(), *s)
        });
    }
    // Terms a method or equation already told are not told again; phrases before single words.
    // Nor is a piece of a method either paper names ("eddy simulation" of "large eddy
    // simulation"): the method is the thing, told or not.
    let told: Vec<String> = out
        .iter()
        .map(|x| names::key(&x.name))
        .chain(a.mentions.iter().chain(&b.mentions).map(|m| m.key.clone()))
        .filter(|k| !k.is_empty())
        .collect();
    let mut words: Vec<&(f64, String)> = terms
        .iter()
        .filter(|(_, t)| {
            !told
                .iter()
                .any(|k| piece_of(t, k) || t.contains(k.as_str()))
        })
        .collect();
    words.sort_by(|x, y| {
        y.1.contains(' ')
            .cmp(&x.1.contains(' '))
            .then_with(|| y.0.total_cmp(&x.0))
            .then_with(|| x.1.cmp(&y.1))
    });
    for (w, t) in words.into_iter().take(4) {
        out.push(blank(Channel::Words, t.clone(), *w));
    }
    if let Some((c, x, y)) = close {
        out.push(Shared {
            a: Some(a.paragraphs[x].section.clone()).filter(|s| !s.is_empty()),
            b: Some(b.paragraphs[y].section.clone()).filter(|s| !s.is_empty()),
            ..blank(Channel::Meaning, String::new(), c)
        });
    }
    out
}

/// Document frequency of each node among the papers.
#[must_use]
pub fn node_df(profiles: &[Profile], reg: &Registry) -> HashMap<usize, usize> {
    let mut df = HashMap::new();
    for p in profiles {
        for i in nodes_of(p, reg).into_keys() {
            *df.entry(i).or_insert(0) += 1;
        }
    }
    df
}

/// Cosine of two unit vectors.
fn dot(a: &[f32], b: &[f32]) -> f64 {
    a.iter()
        .zip(b)
        .map(|(x, y)| f64::from(*x) * f64::from(*y))
        .sum()
}

/// Paragraphs that speak for a paper by meaning: its abstract and method paragraphs (the first
/// eight paragraphs when it has neither).
pub(crate) fn telling(p: &Profile) -> Vec<usize> {
    let v: Vec<usize> = p
        .paragraphs
        .iter()
        .enumerate()
        .filter(|(i, x)| {
            *i < p.vectors.len()
                && matches!(
                    x.role,
                    ParagraphRole::Abstract | ParagraphRole::Method | ParagraphRole::Introduction
                )
        })
        .map(|(i, _)| i)
        .take(40)
        .collect();
    if v.is_empty() {
        (0..p.vectors.len().min(8)).collect()
    } else {
        v
    }
}

/// The meaning channel: the highest cosine between the telling paragraphs, and the two.
#[must_use]
pub fn meaning(a: &Profile, b: &Profile) -> Option<(f64, usize, usize)> {
    if a.vectors.is_empty() || b.vectors.is_empty() || a.embedder != b.embedder {
        return None;
    }
    let mut best: Option<(f64, usize, usize)> = None;
    for i in telling(a) {
        for j in telling(b) {
            let c = dot(&a.vectors[i], &b.vectors[j]);
            if best.is_none_or(|(s, _, _)| c > s) {
                best = Some((c, i, j));
            }
        }
    }
    best
}

/// The words channel: shared rare terms by IDF (0–1), with the strongest few.
#[must_use]
pub fn words(
    a: &Profile,
    b: &Profile,
    idf: &HashMap<String, f64, impl std::hash::BuildHasher>,
) -> (f64, Vec<String>) {
    let tb: HashMap<&str, u32> = b.terms.iter().map(|(t, n)| (t.as_str(), *n)).collect();
    let mut shared: Vec<(f64, &str)> = a
        .terms
        .iter()
        .filter_map(|(t, _)| {
            tb.get(t.as_str())?;
            Some((idf.get(t).copied().unwrap_or(0.0), t.as_str()))
        })
        .filter(|(w, _)| *w > 0.0)
        .collect();
    shared.sort_by(|x, y| y.0.total_cmp(&x.0).then_with(|| x.1.cmp(y.1)));
    let top: f64 = shared.iter().take(10).map(|(w, _)| w).sum();
    let norm = 10.0 * idf.values().copied().fold(0.0_f64, f64::max).max(1e-9);
    (
        (top / norm).min(1.0),
        shared
            .iter()
            .take(5)
            .map(|(_, t)| (*t).to_owned())
            .collect(),
    )
}

/// Words that make a phrase say nothing about what a paper is about: sizes and orders, and
/// what journals and publishers are called (a reference list read as text gives "fluid mech").
const NOT_TELLING: &[&str] = &[
    "entire",
    "higher",
    "lower",
    "larger",
    "smaller",
    "largest",
    "smallest",
    "various",
    "different",
    "several",
    "previous",
    "present",
    "following",
    "recent",
    "general",
    "main",
    "total",
    "given",
    "first",
    "second",
    "third",
    "last",
    "next",
    "same",
    "other",
    "many",
    "most",
    "more",
    "less",
    "good",
    "better",
    "best",
    "well",
    "large",
    "small",
    "high",
    "wide",
    "simplified",
    "proposed",
    "novel",
    "typical",
    "certain",
    "whole",
    "full",
    "above",
    "below",
    "journal",
    "mech",
    "phys",
    "math",
    "appl",
    "comput",
    "numer",
    "anal",
    "proc",
    "conf",
    "trans",
    "lett",
    "siam",
    "ieee",
    "aiaa",
    "arxiv",
    "preprint",
    "press",
    "springer",
    "elsevier",
    "wiley",
    "university",
    "vol",
    "volume",
    "page",
    "figure",
    "table",
    "section",
    "equation",
    "chapter",
    "appendix",
];

/// Is a term of two words or more that names something: no word of [`NOT_TELLING`], no stop
/// word, every word of four letters or more.
fn telling_phrase(t: &str) -> bool {
    let words: Vec<&str> = t.split(' ').collect();
    words.len() >= 2
        && !PLAIN_PHRASES.iter().any(|p| piece_of(p, t))
        && words
            .iter()
            .all(|w| w.len() >= 4 && !names::is_stop(w) && !NOT_TELLING.contains(w))
}

/// Phrases every paper of a field writes: they tell nothing of what two papers share.
const PLAIN_PHRASES: &[&str] = &[
    "partial differential",
    "differential equation",
    "numerical simulation",
    "numerical experiment",
    "numerical result",
    "numerical method",
    "numerical solution",
    "approximate solution",
    "exact solution",
    "change sign",
    "mean square",
    "future work",
    "state art",
    "wide range",
    "good agreement",
    "previous work",
    "test case",
    "even though",
    "right hand",
    "hand side",
    "accurate solution",
    "computational cost",
    "ground truth",
    "loss function",
    "training data",
];

/// Is `term` a run of the words of `name`, a word read as the same when one begins the other
/// ("physic informed" in "physics informed neural network")?
fn piece_of(term: &str, name: &str) -> bool {
    let t: Vec<&str> = term.split(' ').collect();
    let n: Vec<&str> = name.split(' ').collect();
    if t.is_empty() || t.len() > n.len() {
        return false;
    }
    let same = |x: &str, y: &str| {
        x == y || (x.len().min(y.len()) >= 4 && (x.starts_with(y) || y.starts_with(x)))
    };
    (0..=n.len() - t.len()).any(|at| t.iter().zip(&n[at..]).all(|(x, y)| same(x, y)))
}

/// A method name worth telling: not generic, and its first word is not one of
/// [`NOT_TELLING`] ("simplified model" is no method's name).
fn telling_method(name: &str) -> bool {
    let words = names::words(name);
    !crate::map::generic(name)
        && words
            .first()
            .is_some_and(|w| !NOT_TELLING.contains(&w.as_str()))
}

/// A name without a leading article, as it is shown.
fn shown(name: &str) -> String {
    // A soft hyphen of the print is no part of a name.
    let n = crate::map::readable(name).replace('\u{ad}', "");
    for article in ["a ", "an ", "the ", "A ", "An ", "The "] {
        if let Some(rest) = n.strip_prefix(article) {
            return rest.to_owned();
        }
    }
    n
}

/// The rare terms two papers share, each with its weight (0–1 of the rarest term's), the
/// rarest first; at most twelve. Words every second paper uses say nothing and are left out.
#[must_use]
pub fn shared_terms(
    a: &Profile,
    b: &Profile,
    idf: &HashMap<String, f64, impl std::hash::BuildHasher>,
) -> Vec<(f64, String)> {
    let top = idf.values().copied().fold(0.0_f64, f64::max).max(1e-9);
    let tb: HashMap<&str, u32> = b.terms.iter().map(|(t, n)| (t.as_str(), *n)).collect();
    let mut v: Vec<(f64, String)> = a
        .terms
        .iter()
        .filter_map(|(t, na)| {
            let nb = tb.get(t.as_str())?;
            let w = idf.get(t).copied().unwrap_or(0.0) / top;
            // Named once in passing on one side is not what the two are about; a single
            // word ("largest", "derived") is rarely a concept, so only phrases are told.
            (w >= 0.5 && (*na).min(*nb) >= 2 && telling_phrase(t)).then(|| (w, t.clone()))
        })
        .collect();
    v.sort_by(|x, y| y.0.total_cmp(&x.0).then_with(|| x.1.cmp(&y.1)));
    v.truncate(12);
    v
}

/// IDF of every term over the papers (terms in one paper only count nothing: they meet no one).
#[must_use]
pub fn term_idf(profiles: &[Profile]) -> HashMap<String, f64> {
    let mut df: HashMap<String, usize> = HashMap::new();
    for p in profiles {
        for (t, _) in &p.terms {
            *df.entry(t.clone()).or_insert(0) += 1;
        }
    }
    #[allow(clippy::cast_precision_loss)] // paper counts
    let n = profiles.len().max(2) as f64;
    df.into_iter()
        .filter(|(_, d)| *d >= 2)
        .map(|(t, d)| {
            #[allow(clippy::cast_precision_loss)]
            let x = (n / d as f64).ln();
            (t, x)
        })
        .collect()
}

/// The sources channel: shared reference keys, and whether one cites the other.
#[must_use]
pub fn sources(a: &Profile, b: &Profile) -> (f64, Vec<String>, bool) {
    let ka: BTreeSet<&str> = a.sources.iter().map(|s| s.key.as_str()).collect();
    let kb: BTreeSet<&str> = b.sources.iter().map(|s| s.key.as_str()).collect();
    let shared: Vec<String> = ka.intersection(&kb).map(|s| (*s).to_owned()).collect();
    let cites = a.own_keys.iter().any(|k| kb.contains(k.as_str()))
        || b.own_keys.iter().any(|k| ka.contains(k.as_str()));
    #[allow(clippy::cast_precision_loss)] // reference counts
    let s = (shared.len() as f64 / 5.0)
        .min(1.0)
        .max(if cites { 0.8 } else { 0.0 });
    (s, shared, cites)
}

/// All channels of one pair.
#[derive(Clone, Debug, Default)]
struct Pair {
    equation: f64,
    method: f64,
    meaning: f64,
    words: f64,
    sources: f64,
}

/// Mean and spread of a paper's scores in one channel, for z-scores.
fn z(x: f64, all: &[f64]) -> f64 {
    if all.len() < 3 {
        return 0.0;
    }
    #[allow(clippy::cast_precision_loss)] // candidate counts
    let n = all.len() as f64;
    let mean = all.iter().sum::<f64>() / n;
    let sd = (all.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / n).sqrt();
    if sd < 1e-9 { 0.0 } else { (x - mean) / sd }
}

/// Edges between the papers (design §16.7): every channel, fused, typed, with evidence.
#[must_use]
#[allow(clippy::too_many_lines)] // one pass that builds the edge and its evidence together
pub fn edges(profiles: &[Profile], reg: &Registry) -> Vec<Edge> {
    let n = profiles.len();
    let df = node_df(profiles, reg);
    let idf = term_idf(profiles);
    let mut pair: HashMap<(usize, usize), Pair> = HashMap::new();
    for i in 0..n {
        for j in i + 1..n {
            let (a, b) = (&profiles[i], &profiles[j]);
            let p = Pair {
                equation: equation(a, b).map_or(0.0, |h| h.score),
                method: method(a, b, reg, &df, n).map_or(0.0, |h| h.score),
                meaning: meaning(a, b).map_or(0.0, |m| m.0),
                words: words(a, b, &idf).0,
                sources: sources(a, b).0,
            };
            pair.insert((i, j), p);
        }
    }
    let get = |i: usize, j: usize| -> &Pair { &pair[&(i.min(j), i.max(j))] };
    // Meaning as a rank: each paper's top-k by meaning (mutual).
    let mut top: Vec<BTreeSet<usize>> = vec![BTreeSet::new(); n];
    let mut zm: HashMap<(usize, usize), f64> = HashMap::new();
    #[allow(clippy::needless_range_loop)] // i is both a paper and an index of `top`
    for i in 0..n {
        let mut others: Vec<(f64, usize)> = (0..n)
            .filter(|&j| j != i)
            .map(|j| (get(i, j).meaning, j))
            .collect();
        let all: Vec<f64> = others.iter().map(|x| x.0).collect();
        for (m, j) in &others {
            let e = zm
                .entry((i.min(*j), i.max(*j)))
                .or_insert(f64::NEG_INFINITY);
            *e = e.max(z(*m, &all));
        }
        others.sort_by(|x, y| y.0.total_cmp(&x.0).then_with(|| x.1.cmp(&y.1)));
        top[i] = others
            .iter()
            .filter(|x| x.0 > 0.0)
            .take(TOP_K)
            .map(|x| x.1)
            .collect();
    }
    let mut out = Vec::new();
    for i in 0..n {
        for j in i + 1..n {
            let (a, b) = (&profiles[i], &profiles[j]);
            let p = get(i, j);
            let mutual = top[i].contains(&j) && top[j].contains(&i);
            let zmean = zm.get(&(i, j)).copied().unwrap_or(0.0);
            let strong_meaning = mutual && zmean >= 1.0;
            let strong = p.equation >= 0.4 || p.method >= 0.3 || p.sources >= 0.4;
            if !strong && !strong_meaning {
                continue;
            }
            let mut channels = Vec::new();
            let mut agree = 0u32;
            let mut push = |c: Channel, s: f64, on: bool| {
                if s > 0.0 {
                    channels.push(ChannelScore {
                        channel: c,
                        score: (s * 1000.0).round() / 1000.0,
                    });
                }
                if on {
                    agree += 1;
                }
            };
            push(Channel::Equation, p.equation, p.equation >= 0.4);
            push(Channel::Method, p.method, p.method >= 0.3);
            push(Channel::Meaning, p.meaning, strong_meaning);
            push(Channel::Words, p.words, p.words >= 0.3);
            push(Channel::Sources, p.sources, p.sources >= 0.4);
            let mut evidence = Vec::new();
            let quote = |side, paper: &Profile, page, q: &str| Evidence {
                side,
                source: EvidenceSource::Paper,
                paper: Some(paper.paper),
                page: Some(page),
                quote: q.to_owned(),
            };
            let eq_any = equation(a, b);
            let eq = eq_any.clone().filter(|h| h.score >= 0.4);
            let hits = methods(a, b, reg, &df, n);
            let me = hits.first().cloned().filter(|h| h.score >= 0.3);
            // The same equation says more than a method both only name: it decides the kind
            // when it is clearly the stronger of the two.
            let me = me.filter(|m| eq.as_ref().is_none_or(|e| e.score < m.score + 0.15));
            let kind = if let Some(m) = &me {
                evidence.push(quote(Side::A, a, m.a.page, &m.a.quote));
                evidence.push(quote(Side::B, b, m.b.page, &m.b.quote));
                if let Some(s) = &m.stated {
                    evidence.push(Evidence {
                        side: Side::Node,
                        source: if m.known {
                            EvidenceSource::Known
                        } else {
                            EvidenceSource::Pack
                        },
                        paper: None,
                        page: None,
                        quote: s.clone(),
                    });
                }
                match m.relation {
                    Relation::Equivalent if m.a.key == m.b.key => EdgeKind::SameMethod,
                    Relation::Equivalent => EdgeKind::SameMethodOtherNames,
                    Relation::SpecialCaseOf | Relation::GeneralisationOf => EdgeKind::SpecialCase,
                    Relation::VariantOf | Relation::SameFamily => {
                        if eq.is_some() {
                            EdgeKind::SameEquation
                        } else {
                            EdgeKind::CrossFieldAnalogy
                        }
                    }
                }
            } else if let Some(e) = &eq {
                evidence.push(quote(Side::A, a, e.a.page, &e.a.quote));
                evidence.push(quote(Side::B, b, e.b.page, &e.b.quote));
                EdgeKind::SameEquation
            } else if p.sources >= 0.4 {
                let (_, shared, _) = sources(a, b);
                if let Some(k) = shared.first() {
                    evidence.push(Evidence {
                        side: Side::Node,
                        source: EvidenceSource::Source,
                        paper: None,
                        page: None,
                        quote: k.clone(),
                    });
                }
                EdgeKind::SharedSource
            } else {
                if let Some((_, x, y)) = meaning(a, b) {
                    evidence.push(quote(
                        Side::A,
                        a,
                        a.paragraphs[x].pages[0],
                        &a.paragraphs[x].text,
                    ));
                    evidence.push(quote(
                        Side::B,
                        b,
                        b.paragraphs[y].pages[0],
                        &b.paragraphs[y].text,
                    ));
                }
                EdgeKind::Related
            };
            // A method paper and a paper whose equation that method solves (design §10.3).
            let kind = if kind == EdgeKind::SameEquation && applied(a, b, reg) {
                EdgeKind::MethodAppliedToProblem
            } else {
                kind
            };
            if let Some(e) = &eq
                && kind != EdgeKind::SameEquation
                && kind != EdgeKind::MethodAppliedToProblem
            {
                evidence.push(quote(Side::A, a, e.a.page, &e.a.quote));
                evidence.push(quote(Side::B, b, e.b.page, &e.b.quote));
            }
            let best = p.equation.max(p.method).max(p.sources * 0.8);
            let meaning_part = if strong_meaning {
                (zmean / 3.0).min(0.4)
            } else {
                0.0
            };
            let mut confidence =
                (best.max(meaning_part) + 0.1 * f64::from(agree.saturating_sub(1))).min(1.0);
            if kind == EdgeKind::Related {
                confidence = confidence.min(0.5);
            }
            let id = edge_id(a.paper, b.paper);
            out.push(Edge {
                id,
                a: a.paper,
                b: b.paper,
                kind,
                confidence: (confidence * 1000.0).round() / 1000.0,
                channels,
                explanation: None,
                evidence,
                shared: shared_of(
                    a,
                    b,
                    reg,
                    eq_any.as_ref(),
                    &hits,
                    &shared_terms(a, b, &idf),
                    &sources(a, b),
                    meaning(a, b).filter(|_| strong_meaning || kind == EdgeKind::Related),
                ),
            });
        }
    }
    out.sort_by(|x, y| {
        y.confidence
            .total_cmp(&x.confidence)
            .then_with(|| x.id.cmp(&y.id))
    });
    out
}

/// Does one paper develop a method for a problem the other states: one paper's equation is met
/// and only one of them names a method node the other does not.
fn applied(a: &Profile, b: &Profile, reg: &Registry) -> bool {
    let na: BTreeSet<usize> = nodes_of(a, reg).into_keys().collect();
    let nb: BTreeSet<usize> = nodes_of(b, reg).into_keys().collect();
    let own = |p: &Profile, s: &BTreeSet<usize>| {
        p.mentions.iter().any(|m| {
            m.role == ParagraphRole::Method
                && m.count >= 3
                && reg.find(&m.name).is_some_and(|i| s.contains(&i))
        })
    };
    let a_only: BTreeSet<usize> = na.difference(&nb).copied().collect();
    let b_only: BTreeSet<usize> = nb.difference(&na).copied().collect();
    own(a, &a_only) != own(b, &b_only)
}

/// An edge's id: the two papers in order.
#[must_use]
pub fn edge_id(a: PaperId, b: PaperId) -> String {
    let (x, y) = if a <= b { (a, b) } else { (b, a) };
    format!("{x}~{y}")
}

#[cfg(test)]
mod tests;
