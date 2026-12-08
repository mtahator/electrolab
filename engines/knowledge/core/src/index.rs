//! The index ports (`TextIndex`, `VectorIndex`, `Embedder`) and the exact vector adapter of ADR-008:
//! f16 vectors in one array, searched by brute-force dot products over all cores.

use std::collections::HashSet;

use half::f16;
use half::slice::HalfFloatSliceExt;

/// What goes into the text index for a passage.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextDoc {
    /// Passage id (`<paper>/<n>`).
    pub id: String,
    /// The paper.
    pub paper: String,
    /// Its text.
    pub text: String,
    /// The section's heading.
    pub section: String,
}

/// Keyword search (BM25).
pub trait TextIndex: Send + Sync {
    /// Put the passages of a paper, replacing those it had.
    ///
    /// # Errors
    /// The index cannot be written.
    fn put(&self, paper: &str, docs: &[TextDoc]) -> Result<(), String>;
    /// Remove a paper.
    ///
    /// # Errors
    /// The index cannot be written.
    fn remove(&self, paper: &str) -> Result<(), String>;
    /// The best `k` passages for `query` (`(id, score)`), only of `papers` when given.
    ///
    /// # Errors
    /// The index cannot be read.
    fn search(
        &self,
        query: &str,
        papers: Option<&HashSet<String>>,
        k: usize,
    ) -> Result<Vec<(String, f32)>, String>;
    /// How many passages of each paper are indexed.
    fn count(&self, paper: &str) -> usize;
}

/// Vectors of texts from an embedding model.
pub trait Embedder: Send + Sync {
    /// The model's id (vectors of different models are never mixed).
    fn model(&self) -> String;
    /// One unit vector per text.
    ///
    /// # Errors
    /// The model failed.
    fn embed(&self, texts: &[String]) -> Result<Vec<Vec<f32>>, String>;
}

/// Meaning search.
pub trait VectorIndex: Send + Sync {
    /// Put the vectors of a paper's passages, replacing those it had.
    fn put(&mut self, paper: &str, ids: &[String], vectors: &[Vec<f32>]);
    /// Remove a paper.
    fn remove(&mut self, paper: &str);
    /// The best `k` (`(id, cosine)`), only of `papers` when given.
    fn search(
        &self,
        query: &[f32],
        papers: Option<&HashSet<String>>,
        k: usize,
    ) -> Vec<(String, f32)>;
    /// Vectors of a paper.
    fn count(&self, paper: &str) -> usize;
}

/// Exact search over f16 vectors (ADR-008).
#[derive(Debug, Default, Clone)]
pub struct ExactVectors {
    dim: usize,
    data: Vec<f16>,
    ids: Vec<String>,
    papers: Vec<String>,
}

impl ExactVectors {
    /// Empty.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Number of vectors.
    #[must_use]
    pub fn len(&self) -> usize {
        self.ids.len()
    }

    /// No vectors.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.ids.is_empty()
    }

    /// The vectors of a paper as f16 bytes (little endian) with their ids, for keeping on disk.
    #[must_use]
    pub fn export(&self, paper: &str) -> (Vec<String>, Vec<u8>) {
        let mut ids = vec![];
        let mut bytes = vec![];
        for (i, p) in self.papers.iter().enumerate() {
            if p == paper {
                ids.push(self.ids[i].clone());
                for v in &self.data[i * self.dim..(i + 1) * self.dim] {
                    bytes.extend_from_slice(&v.to_le_bytes());
                }
            }
        }
        (ids, bytes)
    }

    /// Put vectors kept by [`Self::export`].
    pub fn import(&mut self, paper: &str, ids: &[String], bytes: &[u8]) {
        if ids.is_empty() {
            return;
        }
        let dim = bytes.len() / 2 / ids.len();
        let halves: Vec<f16> = bytes
            .as_chunks::<2>()
            .0
            .iter()
            .map(|b| f16::from_le_bytes([b[0], b[1]]))
            .collect();
        let vectors: Vec<Vec<f32>> = halves
            .chunks_exact(dim)
            .map(|c| c.iter().map(|h| h.to_f32()).collect())
            .collect();
        self.put(paper, ids, &vectors);
    }
}

impl VectorIndex for ExactVectors {
    fn put(&mut self, paper: &str, ids: &[String], vectors: &[Vec<f32>]) {
        self.remove(paper);
        for (id, v) in ids.iter().zip(vectors) {
            if self.dim == 0 {
                self.dim = v.len();
            }
            if v.len() != self.dim || self.dim == 0 {
                continue;
            }
            let mut h = vec![f16::ZERO; self.dim];
            h.convert_from_f32_slice(v);
            self.data.extend_from_slice(&h);
            self.ids.push(id.clone());
            self.papers.push(paper.to_string());
        }
    }

    fn remove(&mut self, paper: &str) {
        if !self.papers.iter().any(|p| p == paper) {
            return;
        }
        let dim = self.dim;
        let mut data = Vec::with_capacity(self.data.len());
        let mut ids = vec![];
        let mut papers = vec![];
        for (i, p) in self.papers.iter().enumerate() {
            if p != paper {
                data.extend_from_slice(&self.data[i * dim..(i + 1) * dim]);
                ids.push(self.ids[i].clone());
                papers.push(p.clone());
            }
        }
        self.data = data;
        self.ids = ids;
        self.papers = papers;
    }

    fn search(
        &self,
        query: &[f32],
        papers: Option<&HashSet<String>>,
        k: usize,
    ) -> Vec<(String, f32)> {
        if self.dim == 0 || query.len() != self.dim || k == 0 {
            return vec![];
        }
        let n = self.ids.len();
        let threads = std::thread::available_parallelism()
            .map_or(1, std::num::NonZero::get)
            .min(16);
        let per = n.div_ceil(threads).max(1024);
        let dim = self.dim;
        let mut best: Vec<(usize, f32)> = std::thread::scope(|sc| {
            let handles: Vec<_> = (0..n.div_ceil(per))
                .map(|t| {
                    sc.spawn(move || {
                        let mut buf = vec![0f32; dim];
                        let mut top: Vec<(usize, f32)> = Vec::with_capacity(k + 1);
                        for i in t * per..((t + 1) * per).min(n) {
                            if papers.is_some_and(|ps| !ps.contains(&self.papers[i])) {
                                continue;
                            }
                            self.data[i * dim..(i + 1) * dim].convert_to_f32_slice(&mut buf);
                            let s: f32 = buf.iter().zip(query).map(|(a, b)| a * b).sum();
                            keep(&mut top, (i, s), k);
                        }
                        top
                    })
                })
                .collect();
            handles
                .into_iter()
                .flat_map(|h| h.join().unwrap_or_default())
                .collect()
        });
        best.sort_by(|a, b| b.1.total_cmp(&a.1));
        best.truncate(k);
        best.into_iter()
            .map(|(i, s)| (self.ids[i].clone(), s))
            .collect()
    }

    fn count(&self, paper: &str) -> usize {
        self.papers.iter().filter(|p| *p == paper).count()
    }
}

/// Keep the best `k` in `top`.
fn keep(top: &mut Vec<(usize, f32)>, x: (usize, f32), k: usize) {
    if top.len() < k {
        top.push(x);
        return;
    }
    if let Some((w, worst)) = top
        .iter()
        .enumerate()
        .min_by(|a, b| a.1.1.total_cmp(&b.1.1))
        .map(|(w, v)| (w, v.1))
        && x.1 > worst
    {
        top[w] = x;
    }
}

/// A deterministic embedder for tests and for checking the index without a model: hashed word
/// stems (and pairs of them) into a unit vector. It finds shared words, not meaning.
#[derive(Debug, Clone)]
pub struct HashEmbedder {
    /// Length of the vectors.
    pub dim: usize,
}

impl Embedder for HashEmbedder {
    fn model(&self) -> String {
        format!("hash-{}", self.dim)
    }

    fn embed(&self, texts: &[String]) -> Result<Vec<Vec<f32>>, String> {
        Ok(texts.iter().map(|t| hash_vector(t, self.dim)).collect())
    }
}

/// See [`HashEmbedder`].
#[must_use]
pub fn hash_vector(text: &str, dim: usize) -> Vec<f32> {
    let mut v = vec![0f32; dim.max(1)];
    for w in crate::content(text) {
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        for b in w.bytes() {
            h ^= u64::from(b);
            h = h.wrapping_mul(0x0100_0000_01b3);
        }
        #[allow(clippy::cast_possible_truncation)]
        let i = (h % v.len() as u64) as usize;
        v[i] += if h & 1 == 0 { 1.0 } else { -1.0 };
    }
    let norm = v.iter().map(|x| x * x).sum::<f32>().sqrt();
    if norm > 0.0 {
        for x in &mut v {
            *x /= norm;
        }
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_vectors_find_the_nearest_and_keep_papers_apart() {
        let mut ix = ExactVectors::new();
        let e = HashEmbedder { dim: 64 };
        let texts: Vec<String> = [
            "heat transfer in pipes",
            "neural network training",
            "pipe flow heat",
        ]
        .map(String::from)
        .to_vec();
        let v = e.embed(&texts).unwrap();
        ix.put("a", &["a/0".into(), "a/1".into()], &v[..2]);
        ix.put("b", &["b/0".into()], &v[2..]);
        let q = hash_vector("heat transfer pipes", 64);
        let r = ix.search(&q, None, 2);
        assert_eq!(r[0].0, "a/0");
        let only_b: HashSet<String> = ["b".to_string()].into();
        let r = ix.search(&q, Some(&only_b), 5);
        assert_eq!(r.len(), 1);
        assert_eq!(r[0].0, "b/0");
        let (ids, bytes) = ix.export("a");
        ix.remove("a");
        assert_eq!(ix.len(), 1);
        ix.import("a", &ids, &bytes);
        assert_eq!(ix.count("a"), 2);
        assert_eq!(ix.search(&q, None, 1)[0].0, "a/0");
    }
}
