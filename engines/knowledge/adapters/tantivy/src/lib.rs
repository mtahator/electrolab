//! `TextIndex` adapter: BM25 over passages with tantivy (Knowledge contract, KNO.3).
//!
//! Each passage is indexed by its text (English stems), its text with notation folded (`C_{p}` =
//! `Cp`) and its section heading. A query is read leniently: whatever a person types never fails.

use std::collections::HashSet;
use std::path::Path;
use std::sync::Mutex;

use ep_knowledge_core::fuse::fold;
use ep_knowledge_core::index::{TextDoc, TextIndex};
use tantivy::collector::{Count, TopDocs};
use tantivy::directory::MmapDirectory;
use tantivy::query::{BooleanQuery, Occur, Query, QueryParser, TermQuery, TermSetQuery};
use tantivy::schema::{
    Field, IndexRecordOption, STORED, STRING, Schema, TextFieldIndexing, TextOptions, Value,
};
use tantivy::{Index, IndexReader, IndexWriter, ReloadPolicy, TantivyDocument, Term, doc};

/// Memory for the writer.
const HEAP: usize = 50_000_000;

/// The word index.
pub struct Tantivy {
    index: Index,
    reader: IndexReader,
    /// Writing is one at a time; the writer (and its lock on the folder) lives only while writing.
    writing: Mutex<()>,
    id: Field,
    paper: Field,
    text: Field,
    folded: Field,
    section: Field,
}

fn e(x: impl std::fmt::Display) -> String {
    x.to_string()
}

impl Tantivy {
    fn schema() -> Schema {
        let mut b = Schema::builder();
        let words = TextOptions::default().set_indexing_options(
            TextFieldIndexing::default()
                .set_tokenizer("en_stem")
                .set_index_option(IndexRecordOption::WithFreqsAndPositions),
        );
        b.add_text_field("id", STRING | STORED);
        b.add_text_field("paper", STRING | STORED);
        b.add_text_field("text", words.clone());
        b.add_text_field("folded", words.clone());
        b.add_text_field("section", words);
        b.build()
    }

    /// An index kept in `dir` (made when missing).
    ///
    /// # Errors
    /// The folder cannot be used.
    pub fn open(dir: &Path) -> Result<Self, String> {
        std::fs::create_dir_all(dir).map_err(e)?;
        let d = MmapDirectory::open(dir).map_err(e)?;
        let index = Index::open_or_create(d, Self::schema()).map_err(e)?;
        Self::with(index)
    }

    /// An index in memory (tests).
    ///
    /// # Errors
    /// Never in practice.
    pub fn in_memory() -> Result<Self, String> {
        Self::with(Index::create_in_ram(Self::schema()))
    }

    fn with(index: Index) -> Result<Self, String> {
        let s = index.schema();
        let f = |n: &str| s.get_field(n).map_err(e);
        let reader = index
            .reader_builder()
            .reload_policy(ReloadPolicy::Manual)
            .try_into()
            .map_err(e)?;
        Ok(Self {
            id: f("id")?,
            paper: f("paper")?,
            text: f("text")?,
            folded: f("folded")?,
            section: f("section")?,
            reader,
            writing: Mutex::new(()),
            index,
        })
    }

    /// Change the index with a writer of its own, then make the change seen.
    fn write(
        &self,
        f: impl FnOnce(&mut IndexWriter<TantivyDocument>) -> Result<(), String>,
    ) -> Result<(), String> {
        let _one = self.writing.lock().map_err(e)?;
        let mut w: IndexWriter<TantivyDocument> = self.index.writer(HEAP).map_err(e)?;
        f(&mut w)?;
        w.commit().map_err(e)?;
        w.wait_merging_threads().map_err(e)?;
        self.reader.reload().map_err(e)
    }
}

impl TextIndex for Tantivy {
    fn put(&self, paper: &str, docs: &[TextDoc]) -> Result<(), String> {
        self.write(|w| {
            w.delete_term(Term::from_field_text(self.paper, paper));
            for d in docs {
                w.add_document(doc!(
                    self.id => d.id.as_str(),
                    self.paper => paper,
                    self.text => d.text.as_str(),
                    self.folded => fold(&d.text),
                    self.section => d.section.as_str(),
                ))
                .map_err(e)?;
            }
            Ok(())
        })
    }

    fn remove(&self, paper: &str) -> Result<(), String> {
        self.write(|w| {
            w.delete_term(Term::from_field_text(self.paper, paper));
            Ok(())
        })
    }

    fn search(
        &self,
        query: &str,
        papers: Option<&HashSet<String>>,
        k: usize,
    ) -> Result<Vec<(String, f32)>, String> {
        let mut parser =
            QueryParser::for_index(&self.index, vec![self.text, self.folded, self.section]);
        parser.set_field_boost(self.section, 0.5);
        // Only words: characters the query language would read as operators are spaces.
        let plain: String = format!("{query} {}", fold(query))
            .chars()
            .map(|c| if c.is_alphanumeric() { c } else { ' ' })
            .collect();
        let (q, _) = parser.parse_query_lenient(&plain);
        let q: Box<dyn Query> = match papers {
            Some(ps) => Box::new(BooleanQuery::new(vec![
                (Occur::Must, q),
                (
                    Occur::Must,
                    Box::new(TermSetQuery::new(
                        ps.iter().map(|p| Term::from_field_text(self.paper, p)),
                    )),
                ),
            ])),
            None => q,
        };
        let searcher = self.reader.searcher();
        let top = searcher
            .search(&q, &TopDocs::with_limit(k.max(1)).order_by_score())
            .map_err(e)?;
        let mut out = vec![];
        for (score, addr) in top {
            let d: TantivyDocument = searcher.doc(addr).map_err(e)?;
            if let Some(id) = d.get_first(self.id).and_then(|v| v.as_str()) {
                out.push((id.to_string(), score));
            }
        }
        Ok(out)
    }

    fn count(&self, paper: &str) -> usize {
        let q = TermQuery::new(
            Term::from_field_text(self.paper, paper),
            IndexRecordOption::Basic,
        );
        self.reader.searcher().search(&q, &Count).unwrap_or(0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(id: &str, paper: &str, text: &str) -> TextDoc {
        TextDoc {
            id: id.into(),
            paper: paper.into(),
            text: text.into(),
            section: "Method".into(),
        }
    }

    #[test]
    fn words_stems_and_symbols_are_found_and_papers_kept_apart() {
        let ix = Tantivy::in_memory().unwrap();
        ix.put(
            "a",
            &[
                d(
                    "a/0",
                    "a",
                    "The heat capacity C_{p} is measured at constant pressure.",
                ),
                d("a/1", "a", "Training neural networks takes many epochs."),
            ],
        )
        .unwrap();
        ix.put(
            "b",
            &[d("b/0", "b", "We trained the network for ten epochs.")],
        )
        .unwrap();
        assert_eq!(ix.count("a"), 2);
        let r = ix.search("Cp", None, 5).unwrap();
        assert_eq!(r[0].0, "a/0");
        let r = ix.search("training", None, 5).unwrap();
        assert_eq!(r.len(), 2, "stems: trained = training");
        let only: HashSet<String> = ["b".to_string()].into();
        let r = ix
            .search("training (epochs) AND -[", Some(&only), 5)
            .unwrap();
        assert_eq!(
            r.iter().map(|x| x.0.as_str()).collect::<Vec<_>>(),
            vec!["b/0"]
        );
        ix.put("a", &[d("a/0", "a", "Something else.")]).unwrap();
        assert_eq!(ix.count("a"), 1, "replaced");
        ix.remove("b").unwrap();
        assert_eq!(
            ix.search("epochs", None, 5).unwrap(),
            [] as [(std::string::String, f32); 0]
        );
    }

    #[test]
    fn an_index_on_disk_is_there_again() {
        let dir = tempfile::tempdir().unwrap();
        {
            let ix = Tantivy::open(dir.path()).unwrap();
            ix.put("a", &[d("a/0", "a", "Reynolds number")]).unwrap();
        }
        let ix = Tantivy::open(dir.path()).unwrap();
        assert_eq!(ix.search("reynolds", None, 3).unwrap()[0].0, "a/0");
    }
}
