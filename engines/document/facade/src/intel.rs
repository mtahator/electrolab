//! Document intelligence commands (P1.M4): background preparation, objects, region lookup,
//! contents, mentions, citation markers, references, equations and tables.
//!
//! Results are derived data: per-page objects go to the result cache (keyed by file, page, rules
//! version and layout model), so preparation resumes where it stopped and costs nothing twice.
//! Paper-wide analysis (headings, reference list) is recomputed from the text and kept in memory.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

use ep_bus::cache::cache_key;
use ep_bus::{CommandError, Cx};
use ep_document_contract::{
    CitationMarker, ClearLinkOverride, Contents, DocObject, Equation, EquationRequest, FileOnly,
    Furniture, FurnitureLine, Link, LinkOverride, LinkReview, LinkTo, Mention, MentionKind,
    Missing, ModelInfo, ObjectKind, ObjectRef, ObjectsRequest, Ocred, OverrideKind, PageColors,
    PageObjects, PageText, Preparation, PrepareRequest, Reference, ReferenceFix, RegionHit,
    RegionRequest, SetLinkOverrides, SetReferenceFixes, Stage, StageState, StageStatus, Table,
    TableRequest, errors, intel_errors, intel_events,
};
use ep_document_core::intel::formula::FormulaModel;
use ep_document_core::intel::headings::{self, Heading};
use ep_document_core::intel::{
    self as core, LayoutModel, Line, formula, furniture, layout, mentions, references, tables,
};
use ep_document_core::pdf::{Bitmap, PageGeom};
use ep_types::{BlobRef, Hash, MediaType, PageRect};
use serde_json::json;

use crate::models::{self, LAYOUT};
use crate::{Document, backend_err, blocking, png};

/// Version of the rules that shape objects; bump to recompute cached objects.
const INTEL_IMPL: &str = "intel-8";
/// Papers whose analysis stays in memory.
const ANALYSES: usize = 4;
/// Width the page is rendered at for the layout model.
const LAYOUT_RENDER_W: u32 = 800;
/// A page with fewer characters than this has no usable text layer.
const MIN_CHARS: usize = 20;

/// The paper-wide analysis: every page's text and lines, headings, reference list.
pub(crate) struct Analysis {
    pages: Vec<PageText>,
    /// Lines of each page without page furniture.
    lines: Vec<Vec<Line>>,
    /// The furniture that was left out.
    furniture: Vec<FurnitureLine>,
    /// The PDF's own links of each page.
    links: Vec<Vec<Link>>,
    heads: Vec<Heading>,
    refs: Vec<Reference>,
    image_only: Vec<u32>,
}

/// Mention kinds and object kinds share these keys for looking a number up.
fn target_key(kind: MentionKind, word: &str) -> Option<&'static str> {
    Some(match kind {
        MentionKind::Figure => "figure",
        MentionKind::Table => "table",
        MentionKind::Equation => "equation",
        MentionKind::Section => "section",
        MentionKind::Appendix => "appendix",
        MentionKind::Algorithm => "algorithm",
        MentionKind::Statement => statement_word(word)?,
        MentionKind::Supplementary => return None,
    })
}

/// "Theorem", "Thm.", "Lemmas" → "theorem", "lemma" (a theorem 1 and a lemma 1 are two things).
fn statement_word(word: &str) -> Option<&'static str> {
    let w = word.split_whitespace().last().unwrap_or("").to_lowercase();
    Some(if w.starts_with("theorem") || w.starts_with("thm") {
        "theorem"
    } else if w.starts_with("lemma") {
        "lemma"
    } else if w.starts_with("def") {
        "definition"
    } else if w.starts_with("prop") {
        "proposition"
    } else if w.starts_with("corollar") {
        "corollary"
    } else if w.starts_with("box") {
        "box"
    } else {
        return None;
    })
}

/// "A.1" and "A1" are one number.
fn number_key(n: &str) -> String {
    let n = n.trim().trim_matches(['(', ')']);
    match n.char_indices().nth(1) {
        Some((i, '.')) if n.starts_with(|c: char| c.is_ascii_alphabetic()) => {
            format!("{}{}", &n[..i], &n[i + 1..])
        }
        _ => n.to_string(),
    }
}

/// Page-model state of the engine.
#[derive(Default)]
pub(crate) struct Models {
    dirs: Vec<PathBuf>,
    layout: Option<Arc<dyn LayoutModel>>,
    formula: Option<Arc<dyn FormulaModel>>,
}

static RUNTIME: OnceLock<Result<ep_document_adapter_onnx::Runtime, String>> = OnceLock::new();

fn no_object(what: impl std::fmt::Display) -> CommandError {
    CommandError::failed(intel_errors::NO_OBJECT, what)
}

fn crop(bmp: &Bitmap, x0: u32, y0: u32, x1: u32, y1: u32) -> Bitmap {
    let (x1, y1) = (x1.min(bmp.width), y1.min(bmp.height));
    let (w, h) = (x1.saturating_sub(x0).max(1), y1.saturating_sub(y0).max(1));
    let mut rgba = Vec::with_capacity((w * h * 4) as usize);
    for y in y0..y0 + h {
        let row = ((y.min(bmp.height - 1) * bmp.width + x0) * 4) as usize;
        let end = (row + (w * 4) as usize).min(bmp.rgba.len());
        rgba.extend_from_slice(&bmp.rgba[row..end]);
    }
    rgba.resize((w * h * 4) as usize, 255);
    Bitmap {
        width: w,
        height: h,
        rgba,
    }
}

impl Document {
    /// Folders that hold page models (the app's bundled ones first, then downloaded ones), and
    /// load every model found there: the layout model and PP-OCR text recognition. Hosts call
    /// this at start-up and again after a model was downloaded.
    ///
    /// # Errors
    /// ONNX Runtime or a present model could not be loaded (the engine keeps working without).
    pub fn load_page_models(&self, dirs: &[PathBuf]) -> Result<(), String> {
        self.models.write().dirs = dirs.to_vec();
        // A model the user removed is unloaded.
        if !models::LAYOUT.present(dirs) {
            self.models.write().layout = None;
        }
        let formula_files = (
            models::FORMULA_RESIZER.find(dirs),
            models::FORMULA_ENCODER.find(dirs),
            models::FORMULA_DECODER.find(dirs),
            models::FORMULA_TOKENIZER.find(dirs),
        );
        let formula_present = matches!(formula_files, (Some(_), Some(_), Some(_), Some(_)));
        if !formula_present {
            self.models.write().formula = None;
        }
        let need = models::LAYOUT.present(dirs) || models::OCR_REC.present(dirs) || formula_present;
        if !need {
            return Ok(());
        }
        let runtime = RUNTIME
            .get_or_init(|| {
                let lib = models::find_onnxruntime()
                    .ok_or_else(|| "ONNX Runtime is not installed".to_string())?;
                ep_document_adapter_onnx::Runtime::load(&lib)
            })
            .as_ref()
            .map_err(Clone::clone)?;
        if let Some(p) = LAYOUT.find(dirs) {
            self.models.write().layout = Some(Arc::new(runtime.layout(&p)?));
        }
        if let (Some(det), Some(rec), Some(dict)) = (
            models::OCR_DET.find(dirs),
            models::OCR_REC.find(dirs),
            models::OCR_DICT.find(dirs),
        ) {
            *self.ocr.write() = Some(Arc::new(runtime.ppocr(&det, &rec, &dict)?));
        }
        if let (Some(r), Some(e), Some(d), Some(t)) = formula_files {
            self.models.write().formula = Some(Arc::new(runtime.latex_ocr(&r, &e, &d, &t)?));
        }
        Ok(())
    }

    fn formula_model(&self) -> Option<Arc<dyn FormulaModel>> {
        self.models.read().formula.clone()
    }

    fn latex_key(file: &BlobRef, object: &str, model: &str) -> Hash {
        cache_key(
            "document.equation_latex",
            INTEL_IMPL,
            &json!({ "file": file.hash, "object": object, "model": model }),
        )
    }

    fn cached_latex(&self, file: &BlobRef, object: &str) -> Option<String> {
        let (_, index) = self.renders.as_ref()?;
        let model = self.formula_model()?;
        index
            .get(&Self::latex_key(file, object, model.id()))
            .and_then(|v| v.as_str().map(str::to_string))
    }

    /// The equation's printed number, as a box, when it sits at the right end of the formula
    /// (it is not part of the formula the model reads).
    fn number_box(pt: &PageText, o: &DocObject) -> Option<PageRect> {
        let label = o.label.as_deref()?;
        let chars: Vec<char> = pt.text.chars().collect();
        let want: Vec<char> = label.chars().collect();
        let mid = f32::midpoint(o.rect.x0, o.rect.x1);
        (0..chars.len().saturating_sub(want.len() - 1))
            .filter(|&i| chars[i..i + want.len()] == want[..])
            .filter_map(|i| {
                pt.boxes[i..i + want.len()]
                    .iter()
                    .flatten()
                    .map(|b| PageRect {
                        page: o.rect.page,
                        x0: b[0],
                        y0: b[1],
                        x1: b[2],
                        y1: b[3],
                    })
                    .reduce(|a, b| a.union(&b))
            })
            .find(|b| {
                b.x0 >= mid
                    && b.x1 <= o.rect.x1 + 2.0
                    && b.y0 >= o.rect.y0 - 2.0
                    && b.y1 <= o.rect.y1 + 2.0
            })
    }

    /// LaTeX of an equation: from the cache, else read by the formula model (the formula cut
    /// from a 4× drawing without its number, split into lines, each line read and the lines
    /// joined). `None` when the formula model is not installed.
    #[allow(clippy::many_single_char_names)] // rect, scale, object as in the region code
    pub(crate) fn equation_latex(
        &self,
        file: &BlobRef,
        path: &Path,
        o: &DocObject,
    ) -> Result<Option<String>, CommandError> {
        let Some(model) = self.formula_model() else {
            return Ok(None);
        };
        if let Some(l) = self.cached_latex(file, &o.id) {
            return Ok(Some(l));
        }
        let page = o.rect.page;
        let (sizes, _) = self.sizes(file.hash, path)?;
        let idx = Self::page_index_of(sizes.len(), page)?;
        let size = sizes[idx as usize];
        let mut r = o.rect;
        let a = self.analysis(file, path)?;
        if let Some(n) = Self::number_box(&a.pages[idx as usize], o) {
            r.x1 = r.x1.min(n.x0 - 1.0);
        }
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // positive, bounded
        let width = ((size.width * 4.0) as u32).clamp(800, 8192);
        let bmp = self
            .backend()?
            .render(path, idx, width)
            .map_err(backend_err)?;
        #[allow(clippy::cast_precision_loss)]
        let s = bmp.width as f32 / size.width.max(1.0);
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let px = |v: f32| (v * s).max(0.0).round() as u32;
        let pad = 3.0;
        let gray = formula::Gray::from_bitmap(
            &bmp,
            px(r.x0 - pad),
            px(r.y0 - pad),
            px(r.x1 + pad),
            px(r.y1 + pad),
        );
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let line_px = (11.0 * s) as u32;
        // The printed number is cut off even when its box was not found in the text.
        let gray = formula::drop_number(&gray, line_px);
        let mut lines = Vec::new();
        for (y0, y1) in formula::split_lines(&gray, line_px) {
            let part = gray.rows(y0.saturating_sub(4), y1 + 4);
            match model.latex(&part) {
                Ok(l) => lines.push(l),
                Err(e) => tracing::warn!(error = %e, "formula model failed on a line"),
            }
        }
        let latex = formula::join_lines(&lines);
        if let Some((_, index)) = self.renders.as_ref() {
            let _ = index.put(&Self::latex_key(file, &o.id, model.id()), &json!(latex));
        }
        Ok(Some(latex))
    }

    /// The model specs (hosts download from these).
    #[must_use]
    pub fn model_specs() -> &'static [models::ModelSpec] {
        models::ALL
    }

    fn ocr_key(hash: &Hash, page: u32, engine: &str) -> Hash {
        cache_key(
            "document.ocr_text",
            INTEL_IMPL,
            &json!({ "file": hash, "page": page, "engine": engine }),
        )
    }

    /// The OCR text of a page, when it was recognised before.
    fn cached_ocr(&self, hash: &Hash, page: u32) -> Option<PageText> {
        let (_, index) = self.renders.as_ref()?;
        ["ppocr"].iter().find_map(|e| {
            index
                .get(&Self::ocr_key(hash, page, e))
                .and_then(|v| serde_json::from_value(v).ok())
        })
    }

    /// The text of a page: the PDF's own, or for a scanned page the recognised text.
    pub(crate) fn page_text_of(
        &self,
        hash: &Hash,
        path: &Path,
        geom: &PageGeom,
        idx: u32,
    ) -> Result<PageText, CommandError> {
        if let Some(t) = self
            .texts
            .lock()
            .iter()
            .find(|(h, _)| h == hash)
            .and_then(|(_, v)| v.get(idx as usize).cloned().flatten())
        {
            return Ok((*t).clone());
        }
        let raw = self.backend()?.chars(path, idx).map_err(backend_err)?;
        let mut pt = ep_document_core::pdf::page_text(idx + 1, geom, &raw);
        if pt.text.chars().filter(|c| !c.is_whitespace()).count() < MIN_CHARS
            && let Some(o) = self.cached_ocr(hash, idx + 1)
        {
            pt = o;
        }
        self.keep_text(*hash, idx, &pt);
        Ok(pt)
    }

    /// Remember a page's text for the other users of it (at most a few files).
    fn keep_text(&self, hash: Hash, idx: u32, pt: &PageText) {
        const FILES: usize = 4;
        let mut cache = self.texts.lock();
        let pos = cache.iter().position(|(h, _)| *h == hash);
        let mut entry = match pos {
            Some(i) => cache.remove(i).unwrap_or((hash, Vec::new())),
            None => (hash, Vec::new()),
        };
        if entry.1.len() <= idx as usize {
            entry.1.resize(idx as usize + 1, None);
        }
        entry.1[idx as usize] = Some(Arc::new(pt.clone()));
        cache.push_front(entry);
        cache.truncate(FILES);
    }

    /// Forget a file's page text (its text changed: OCR).
    pub(crate) fn forget_text(&self, hash: &Hash) {
        self.texts.lock().retain(|(h, _)| h != hash);
    }

    /// Recognise one scanned page and keep its text.
    fn ocr_page(
        &self,
        file: &BlobRef,
        path: &Path,
        g: &[PageGeom],
        page: u32,
    ) -> Result<PageText, CommandError> {
        if let Some(t) = self.cached_ocr(&file.hash, page) {
            return Ok(t);
        }
        let engine = self.ocr.read().clone().ok_or_else(|| {
            CommandError::failed("ocr", "the text recognition models are not downloaded")
        })?;
        let idx = Self::page_index(g, page)?;
        let size = g[idx as usize].size();
        // About 216 dpi, within what the engine accepts.
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let width = ((size.width * 3.0) as u32).clamp(600, 2600);
        let bmp = self
            .backend()?
            .render(path, idx, width)
            .map_err(backend_err)?;
        let lines = engine
            .recognize(&bmp)
            .map_err(|e| CommandError::failed("ocr", e))?;
        let pt = ep_document_core::intel::ocr::page_text(page, size.width, size.height, &lines);
        if let Some((_, index)) = self.renders.as_ref() {
            let _ = index.put(
                &Self::ocr_key(&file.hash, page, engine.id()),
                &serde_json::to_value(&pt).unwrap_or_default(),
            );
        }
        Ok(pt)
    }

    fn layout_model(&self) -> Option<Arc<dyn LayoutModel>> {
        self.models.read().layout.clone()
    }

    /// The paper-wide analysis of a file (cached in memory). It reads every page, so it runs
    /// once per file however many commands ask for it at the same time, as background work
    /// (review 2026-11-15, R2): the page in view is drawn and its text shown first.
    fn analysis(&self, file: &BlobRef, path: &Path) -> Result<Arc<Analysis>, CommandError> {
        if let Some((_, a)) = self.analyses.lock().iter().find(|(h, _)| *h == file.hash) {
            return Ok(a.clone());
        }
        let gate = self
            .analysing
            .lock()
            .entry(file.hash)
            .or_insert_with(|| Arc::new(parking_lot::Mutex::new(())))
            .clone();
        let _one = gate.lock();
        if let Some((_, a)) = self.analyses.lock().iter().find(|(h, _)| *h == file.hash) {
            return Ok(a.clone());
        }
        let a = ep_document_core::pdf::background(|| self.analyse(file, path))?;
        let mut cache = self.analyses.lock();
        if cache.len() >= ANALYSES {
            cache.pop_back();
        }
        cache.push_front((file.hash, a.clone()));
        Ok(a)
    }

    fn analyse(&self, file: &BlobRef, path: &Path) -> Result<Arc<Analysis>, CommandError> {
        let (g, _) = self.geoms(file.hash, path)?;
        let backend = self.backend()?;
        let mut pages = Vec::with_capacity(g.len());
        // Scanned pages are judged by the PDF's own text layer; their recognised text (when
        // there is some) stands in for it. Page text already read for the text layer or search
        // is used as it is (a page with text is not a scanned page).
        let mut image_only = Vec::new();
        for (i, geom) in g.iter().enumerate() {
            let idx = u32::try_from(i).unwrap_or(u32::MAX);
            let known = self
                .texts
                .lock()
                .iter()
                .find(|(h, _)| *h == file.hash)
                .and_then(|(_, v)| v.get(i).cloned().flatten());
            if let Some(t) = known
                && t.text.chars().filter(|c| !c.is_whitespace()).count() >= MIN_CHARS
            {
                pages.push((*t).clone());
                continue;
            }
            let raw = backend.chars(path, idx).map_err(backend_err)?;
            let pt = ep_document_core::pdf::page_text(idx + 1, geom, &raw);
            if pt.text.chars().filter(|c| !c.is_whitespace()).count() < MIN_CHARS {
                image_only.push(idx + 1);
                pages.push(self.cached_ocr(&file.hash, idx + 1).unwrap_or(pt));
            } else {
                self.keep_text(file.hash, idx, &pt);
                pages.push(pt);
            }
        }
        let all: Vec<Vec<Line>> = pages.iter().map(core::lines).collect();
        let sizes: Vec<_> = g.iter().map(PageGeom::size).collect();
        let marks = furniture::furniture(&all, &sizes);
        let lines = furniture::without(&all, &marks);
        let furniture: Vec<FurnitureLine> = all
            .iter()
            .zip(&marks)
            .flat_map(|(ls, ms)| ls.iter().zip(ms).filter(|(_, m)| **m))
            .map(|(l, _)| FurnitureLine {
                rect: l.rect,
                start: l.start,
                end: l.end,
                text: l.text.clone(),
            })
            .collect();
        let n = u32::try_from(g.len()).unwrap_or(0);
        let pdf_links: Vec<Vec<Link>> = (0..n)
            .map(|idx| {
                let raw = backend.links(path, idx).unwrap_or_default();
                raw.iter()
                    .map(|l| Link {
                        rect: g[idx as usize].rect(idx + 1, l.rect),
                        target: ep_document_core::pdf::target_with(&l.dest, |t| {
                            g.get(t as usize).copied()
                        }),
                    })
                    .collect()
            })
            .collect();
        let heads = headings::headings(&lines);
        let refs = references::references(&lines);
        Ok(Arc::new(Analysis {
            pages,
            lines,
            furniture,
            links: pdf_links,
            heads,
            refs,
            image_only,
        }))
    }

    fn objects_key(file: &BlobRef, page: u32, model: &str) -> Hash {
        cache_key(
            "document.objects",
            INTEL_IMPL,
            &json!({ "file": file.hash, "page": page, "model": model }),
        )
    }

    fn cached_objects(&self, file: &BlobRef, page: u32, model: &str) -> Option<PageObjects> {
        let (_, index) = self.renders.as_ref()?;
        index
            .get(&Self::objects_key(file, page, model))
            .and_then(|v| serde_json::from_value(v).ok())
    }

    /// Objects of a page: cached, else computed (with the layout model when `use_model` and it
    /// is loaded; from the text alone otherwise).
    fn page_objects(
        &self,
        file: &BlobRef,
        path: &Path,
        page: u32,
        use_model: bool,
    ) -> Result<PageObjects, CommandError> {
        let model = if use_model { self.layout_model() } else { None };
        let model_id = if model.is_some() { LAYOUT.id } else { "none" };
        // A page done with the model is always better than text alone.
        if let Some(o) = self.cached_objects(file, page, LAYOUT.id) {
            return Ok(o);
        }
        if model.is_none()
            && let Some(o) = self.cached_objects(file, page, "none")
        {
            return Ok(o);
        }
        let a = self.analysis(file, path)?;
        let (g, _) = self.geoms(file.hash, path)?;
        let idx = Self::page_index(&g, page)?;
        let pt = &a.pages[idx as usize];
        let lines = &a.lines[idx as usize];
        let size = g[idx as usize].size();
        let dets = match &model {
            Some(m) => {
                let bmp = self
                    .backend()?
                    .render(path, idx, LAYOUT_RENDER_W)
                    .map_err(backend_err)?;
                let raw = m
                    .detect(&bmp)
                    .map_err(|e| CommandError::failed("model", e))?;
                core::to_page(page, size.width, size.height, &raw)
            }
            None => Vec::new(),
        };
        let objects = layout::objects(page, size, dets, pt, lines, &a.heads);
        let out = PageObjects {
            page,
            objects,
            detected: model.is_some(),
        };
        if let Some((_, index)) = self.renders.as_ref() {
            let _ = index.put(
                &Self::objects_key(file, page, model_id),
                &serde_json::to_value(&out).unwrap_or_default(),
            );
        }
        Ok(out)
    }

    fn preparation_state(&self, file: &BlobRef, a: Option<&Analysis>, pages: u32) -> Preparation {
        let has_model = self.layout_model().is_some();
        let done_objects = (1..=pages)
            .filter(|&p| self.cached_objects(file, p, LAYOUT.id).is_some())
            .count();
        let all_done = u32::try_from(done_objects).is_ok_and(|d| d == pages);
        let done = |b: bool| {
            if b {
                StageStatus::Done
            } else {
                StageStatus::Pending
            }
        };
        let st = |stage, status, done: usize, note: Option<&str>| StageState {
            stage,
            status,
            done: u32::try_from(done).unwrap_or(0),
            total: pages,
            note: note.map(str::to_string),
        };
        let analysed = a.is_some();
        let image_only = a.map(|a| a.image_only.clone()).unwrap_or_default();
        Preparation {
            file: file.clone(),
            stages: vec![
                st(
                    Stage::Text,
                    done(analysed),
                    if analysed { pages as usize } else { 0 },
                    None,
                ),
                st(
                    Stage::Outline,
                    done(analysed),
                    if analysed { pages as usize } else { 0 },
                    None,
                ),
                if has_model || done_objects > 0 {
                    st(Stage::Objects, done(all_done), done_objects, None)
                } else {
                    st(
                        Stage::Objects,
                        StageStatus::Skipped,
                        0,
                        Some("The layout model is not downloaded."),
                    )
                },
                if image_only.is_empty() {
                    st(Stage::Ocr, done(analysed), 0, None)
                } else if self.ocr.read().is_none() {
                    st(
                        Stage::Ocr,
                        StageStatus::Skipped,
                        0,
                        Some("The text recognition models are not downloaded."),
                    )
                } else {
                    let n = image_only
                        .iter()
                        .filter(|&&p| self.cached_ocr(&file.hash, p).is_some())
                        .count();
                    StageState {
                        stage: Stage::Ocr,
                        status: done(n == image_only.len()),
                        done: u32::try_from(n).unwrap_or(0),
                        total: u32::try_from(image_only.len()).unwrap_or(0),
                        note: None,
                    }
                },
                st(
                    Stage::Links,
                    done(analysed),
                    if analysed { pages as usize } else { 0 },
                    None,
                ),
                self.equations_state(file, a.is_some()),
            ],
            image_only_pages: image_only,
        }
    }

    /// Equations stage: how many equations have their LaTeX.
    fn equations_state(&self, file: &BlobRef, analysed: bool) -> StageState {
        if self.formula_model().is_none() {
            return StageState {
                stage: Stage::Equations,
                status: StageStatus::Skipped,
                done: 0,
                total: 0,
                note: Some("The formula model is not downloaded.".into()),
            };
        }
        let eqs = self.cached_equations(file);
        let n = eqs
            .iter()
            .filter(|o| self.cached_latex(file, &o.id).is_some())
            .count();
        StageState {
            stage: Stage::Equations,
            status: if analysed && n == eqs.len() {
                StageStatus::Done
            } else {
                StageStatus::Pending
            },
            done: u32::try_from(n).unwrap_or(0),
            total: u32::try_from(eqs.len()).unwrap_or(0),
            note: None,
        }
    }

    /// Equations of the pages whose objects are already known (no work done here).
    fn cached_equations(&self, file: &BlobRef) -> Vec<DocObject> {
        let Ok(path) = self.path(file) else {
            return Vec::new();
        };
        let Ok((sizes, _)) = self.sizes(file.hash, &path) else {
            return Vec::new();
        };
        let model = self.layout_model().map_or("none", |_| LAYOUT.id);
        (1..=u32::try_from(sizes.len()).unwrap_or(0))
            .filter_map(|p| {
                self.cached_objects(file, p, model)
                    .or_else(|| self.cached_objects(file, p, "none"))
            })
            .flat_map(|po| po.objects)
            .filter(|o| o.kind == ObjectKind::Equation)
            .collect()
    }

    pub(crate) async fn prepare(
        self: Arc<Self>,
        cx: Cx,
        i: PrepareRequest,
    ) -> Result<Preparation, CommandError> {
        let path = self.path(&i.file)?;
        let me = self.clone();
        blocking(move || {
            let (g, _) = me.geoms(i.file.hash, &path)?;
            let pages = u32::try_from(g.len()).unwrap_or(0);
            // One run per file; a second caller gets the state so far.
            if !me.preparing.lock().insert(i.file.hash) {
                let a = me
                    .analyses
                    .lock()
                    .iter()
                    .find(|(h, _)| *h == i.file.hash)
                    .map(|(_, a)| a.clone());
                return Ok(me.preparation_state(&i.file, a.as_deref(), pages));
            }
            // Preparation is background work: the page in view goes first (review R2).
            let result =
                ep_document_core::pdf::background(|| me.run_preparation(&cx, &i, &path, pages));
            me.preparing.lock().remove(&i.file.hash);
            result
        })
        .await
    }

    fn report(&self, cx: &Cx, file: &BlobRef, s: &StageState) {
        cx.progress(s);
        if let Some(bus) = self.bus.lock().upgrade() {
            bus.events().publish(
                intel_events::PREPARING,
                json!({ "file": file, "stage": s }),
                cx.clock.now_ms(),
            );
        }
    }

    #[allow(clippy::too_many_lines)] // one block per stage, in order
    fn run_preparation(
        &self,
        cx: &Cx,
        i: &PrepareRequest,
        path: &Path,
        pages: u32,
    ) -> Result<Preparation, CommandError> {
        let state = |s: Stage, status: StageStatus, done: u32| StageState {
            stage: s,
            status,
            done,
            total: pages,
            note: None,
        };
        self.report(cx, &i.file, &state(Stage::Text, StageStatus::Running, 0));
        let mut a = self.analysis(&i.file, path)?;
        self.report(cx, &i.file, &state(Stage::Text, StageStatus::Done, pages));
        // Scanned pages first get their text (the page in view first), so everything after
        // works on them too.
        let pending: Vec<u32> = a
            .image_only
            .iter()
            .copied()
            .filter(|&p| self.cached_ocr(&i.file.hash, p).is_none())
            .collect();
        if !pending.is_empty() && self.ocr.read().is_some() {
            let (g, _) = self.geoms(i.file.hash, path)?;
            let total = u32::try_from(a.image_only.len()).unwrap_or(0);
            let mut order: Vec<u32> = i
                .first_pages
                .iter()
                .copied()
                .filter(|p| pending.contains(p))
                .collect();
            order.extend(
                pending
                    .iter()
                    .copied()
                    .filter(|p| !i.first_pages.contains(p)),
            );
            let mut done = total - u32::try_from(pending.len()).unwrap_or(0);
            for p in order {
                if cx.is_cancelled() {
                    return Err(CommandError::Cancelled);
                }
                if let Err(e) = self.ocr_page(&i.file, path, &g, p) {
                    tracing::warn!(page = p, error = %e, "OCR failed on a page");
                }
                done += 1;
                let mut s = state(Stage::Ocr, StageStatus::Running, done);
                s.total = total;
                self.report(cx, &i.file, &s);
            }
            // The paper's text changed: analyse again; the search index is rebuilt on next use.
            self.analyses.lock().retain(|(h, _)| *h != i.file.hash);
            self.indexes.lock().retain(|(h, _)| *h != i.file.hash);
            self.forget_text(&i.file.hash);
            a = self.analysis(&i.file, path)?;
        }
        self.report(
            cx,
            &i.file,
            &state(Stage::Outline, StageStatus::Done, pages),
        );
        // Objects: pages in view first, then the rest; each page is stored as it finishes.
        if self.layout_model().is_some() {
            let mut order: Vec<u32> = i
                .first_pages
                .iter()
                .copied()
                .filter(|p| *p >= 1 && *p <= pages)
                .collect();
            order.extend((1..=pages).filter(|p| !i.first_pages.contains(p)));
            let mut done = u32::try_from(
                (1..=pages)
                    .filter(|&p| self.cached_objects(&i.file, p, LAYOUT.id).is_some())
                    .count(),
            )
            .unwrap_or(0);
            for p in order {
                if cx.is_cancelled() {
                    return Err(CommandError::Cancelled);
                }
                if self.cached_objects(&i.file, p, LAYOUT.id).is_some() {
                    continue;
                }
                if let Err(e) = self.page_objects(&i.file, path, p, true) {
                    tracing::warn!(page = p, error = %e, "layout failed on a page");
                }
                done += 1;
                if done.is_multiple_of(2) || done == pages {
                    self.report(
                        cx,
                        &i.file,
                        &state(Stage::Objects, StageStatus::Running, done),
                    );
                }
            }
        }
        // Objects, contents and links are ready: say so now, so the panels update at once.
        self.publish_prepared(cx, &self.preparation_state(&i.file, Some(&a), pages));
        // Then equations as LaTeX, last (about a second per formula line), one at a time.
        if self.formula_model().is_some() {
            let eqs: Vec<DocObject> = self
                .all_objects(&i.file, path)?
                .into_iter()
                .flat_map(|p| p.objects)
                .filter(|o| o.kind == ObjectKind::Equation)
                .collect();
            let total = u32::try_from(eqs.len()).unwrap_or(0);
            for (k, o) in eqs.iter().enumerate() {
                if cx.is_cancelled() {
                    return Err(CommandError::Cancelled);
                }
                if let Err(e) = self.equation_latex(&i.file, path, o) {
                    tracing::warn!(object = %o.id, error = %e, "formula model failed");
                }
                let mut s = state(
                    Stage::Equations,
                    StageStatus::Running,
                    u32::try_from(k + 1).unwrap_or(0),
                );
                s.total = total;
                self.report(cx, &i.file, &s);
            }
        }
        let out = self.preparation_state(&i.file, Some(&a), pages);
        self.publish_prepared(cx, &out);
        Ok(out)
    }

    fn publish_prepared(&self, cx: &Cx, p: &Preparation) {
        if let Some(bus) = self.bus.lock().upgrade() {
            bus.events().publish(
                intel_events::PREPARED,
                serde_json::to_value(p).unwrap_or_default(),
                cx.clock.now_ms(),
            );
        }
    }

    pub(crate) async fn preparation(
        self: Arc<Self>,
        _cx: Cx,
        i: FileOnly,
    ) -> Result<Preparation, CommandError> {
        let path = self.path(&i.file)?;
        let me = self.clone();
        blocking(move || {
            let (g, _) = me.geoms(i.file.hash, &path)?;
            let a = me
                .analyses
                .lock()
                .iter()
                .find(|(h, _)| *h == i.file.hash)
                .map(|(_, a)| a.clone());
            Ok(me.preparation_state(&i.file, a.as_deref(), u32::try_from(g.len()).unwrap_or(0)))
        })
        .await
    }

    pub(crate) async fn objects(
        self: Arc<Self>,
        _cx: Cx,
        i: ObjectsRequest,
    ) -> Result<PageObjects, CommandError> {
        let path = self.path(&i.file)?;
        let me = self.clone();
        blocking(move || me.page_objects(&i.file, &path, i.page, true)).await
    }

    /// Objects of every page: what preparation stored, text alone for the rest (fast).
    fn all_objects(&self, file: &BlobRef, path: &Path) -> Result<Vec<PageObjects>, CommandError> {
        let (g, _) = self.geoms(file.hash, path)?;
        (1..=u32::try_from(g.len()).unwrap_or(0))
            .map(|p| self.page_objects(file, path, p, false))
            .collect()
    }

    pub(crate) async fn contents(
        self: Arc<Self>,
        _cx: Cx,
        i: FileOnly,
    ) -> Result<Contents, CommandError> {
        let path = self.path(&i.file)?;
        let me = self.clone();
        blocking(move || {
            let a = me.analysis(&i.file, &path)?;
            let all = me.all_objects(&i.file, &path)?;
            let pick = |k: ObjectKind| -> Vec<DocObject> {
                let mut v: Vec<DocObject> = all
                    .iter()
                    .flat_map(|p| p.objects.iter())
                    .filter(|o| o.kind == k && o.label.is_some())
                    .cloned()
                    .collect();
                // Without the model, a caption stands for its figure or table.
                if v.is_empty() && matches!(k, ObjectKind::Figure | ObjectKind::Table) {
                    let prefix = if k == ObjectKind::Figure {
                        "Figure"
                    } else {
                        "Table"
                    };
                    v = all
                        .iter()
                        .flat_map(|p| p.objects.iter())
                        .filter(|o| {
                            o.kind == ObjectKind::Caption
                                && o.label.as_deref().is_some_and(|l| l.starts_with(prefix))
                        })
                        .cloned()
                        .collect();
                }
                // One entry per printed label: the first is the object, later ones continue it
                // (a table across pages) or repeat it (a list of figures).
                let mut seen = std::collections::HashSet::new();
                v.retain(|o| o.label.as_ref().is_none_or(|l| seen.insert(l.clone())));
                v
            };
            Ok(Contents {
                sections: headings::outline(&a.heads),
                figures: pick(ObjectKind::Figure),
                tables: pick(ObjectKind::Table),
                equations: pick(ObjectKind::Equation),
            })
        })
        .await
    }

    pub(crate) async fn references(
        self: Arc<Self>,
        _cx: Cx,
        i: FileOnly,
    ) -> Result<Vec<Reference>, CommandError> {
        let path = self.path(&i.file)?;
        let me = self.clone();
        blocking(move || {
            let a = me.analysis(&i.file, &path)?;
            Ok(fixed(&a.refs, &me.reference_fixes_of(&i.file)))
        })
        .await
    }

    #[allow(clippy::too_many_lines)] // find, then name every target, then corrections
    pub(crate) async fn mentions(
        self: Arc<Self>,
        _cx: Cx,
        i: ObjectsRequest,
    ) -> Result<Vec<Mention>, CommandError> {
        let path = self.path(&i.file)?;
        let me = self.clone();
        blocking(move || {
            let a = me.analysis(&i.file, &path)?;
            let pt = a
                .pages
                .get(i.page.saturating_sub(1) as usize)
                .ok_or_else(|| CommandError::failed("bad_page", format!("page {}", i.page)))?;
            let mut found = mentions::mentions(pt);
            if found.is_empty() {
                return Ok(found);
            }
            // Targets: labelled objects of the whole paper, by kind and number.
            let all = me.all_objects(&i.file, &path)?;
            let mut targets: HashMap<(&'static str, String), ObjectRef> = HashMap::new();
            let mut captions: HashMap<(&'static str, String), ObjectRef> = HashMap::new();
            let mut most: HashMap<&'static str, u32> = HashMap::new();
            for po in &all {
                for o in &po.objects {
                    let Some(n) = o.number.clone() else { continue };
                    let label = o.label.as_deref().unwrap_or("");
                    let key = match o.kind {
                        ObjectKind::Figure => "figure",
                        ObjectKind::Table => "table",
                        ObjectKind::Equation => "equation",
                        ObjectKind::Heading if n.starts_with(|c: char| c.is_ascii_uppercase()) => {
                            "appendix"
                        }
                        ObjectKind::Heading => "section",
                        ObjectKind::Code => "algorithm",
                        ObjectKind::Statement => match statement_word(label) {
                            Some(w) => w,
                            None => continue,
                        },
                        ObjectKind::Caption => {
                            let k = if label.starts_with("Table") {
                                "table"
                            } else {
                                "figure"
                            };
                            captions.entry((k, number_key(&n))).or_insert(ObjectRef {
                                page: po.page,
                                id: o.id.clone(),
                            });
                            continue;
                        }
                        _ => continue,
                    };
                    if let Ok(v) = n.parse::<u32>() {
                        let m = most.entry(key).or_insert(0);
                        *m = (*m).max(v);
                    }
                    targets.entry((key, number_key(&n))).or_insert(ObjectRef {
                        page: po.page,
                        id: o.id.clone(),
                    });
                }
            }
            // A caption's own label is not a mention ("Fig. 1 Global marginal …" in Nature).
            let own: Vec<(PageRect, String)> = all
                .iter()
                .filter(|po| po.page == i.page)
                .flat_map(|po| &po.objects)
                .filter_map(|o| {
                    let rect = match o.kind {
                        ObjectKind::Caption => o.rect,
                        _ => o.caption_rect?,
                    };
                    Some((rect, number_key(o.number.as_deref()?)))
                })
                .collect();
            found.retain(|m| {
                let Some(q) = m.quads.first().map(ep_types::PageQuad::bounds) else {
                    return true;
                };
                !own.iter().any(|(r, n)| {
                    q.x0 >= r.x0 - 2.0
                        && q.y0 >= r.y0 - 2.0
                        && q.y0 <= r.y0 + q.height() * 1.5
                        && q.x0 <= r.x0 + 4.0
                        && m.numbers.first().map(|x| number_key(x)) == Some(n.clone())
                })
            });
            // Without the layout model a caption stands for its figure or table.
            for (k, v) in captions {
                if let Ok(n) = k.1.parse::<u32>() {
                    let m = most.entry(k.0).or_insert(0);
                    *m = (*m).max(n);
                }
                targets.entry(k).or_insert(v);
            }
            for m in &mut found {
                let key = target_key(m.kind, &m.word);
                for t in &mut m.targets {
                    if t.missing.is_some() {
                        continue;
                    }
                    let Some(key) = key else { continue };
                    t.object = targets.get(&(key, number_key(&t.number))).cloned();
                    if t.object.is_none()
                        && let (Ok(n), Some(&max)) = (t.number.parse::<u32>(), most.get(key))
                        && matches!(key, "figure" | "table")
                        && max > 0
                        && n > max
                    {
                        t.missing = Some(Missing::NotInPaper);
                    }
                }
                m.target = m.targets.iter().find_map(|t| t.object.clone());
            }
            let overrides = me.overrides(&i.file);
            apply_mention_overrides(i.page, &mut found, &overrides);
            Ok(found)
        })
        .await
    }

    pub(crate) async fn citation_markers(
        self: Arc<Self>,
        _cx: Cx,
        i: ObjectsRequest,
    ) -> Result<Vec<CitationMarker>, CommandError> {
        let path = self.path(&i.file)?;
        let me = self.clone();
        blocking(move || {
            let a = me.analysis(&i.file, &path)?;
            let pt = a
                .pages
                .get(i.page.saturating_sub(1) as usize)
                .ok_or_else(|| CommandError::failed("bad_page", format!("page {}", i.page)))?;
            let refs = fixed(&a.refs, &me.reference_fixes_of(&i.file));
            let mut found = mentions::citation_markers(pt, &refs);
            if let Some(links) = a.links.get(i.page.saturating_sub(1) as usize) {
                mentions::add_link_markers(pt, links, &refs, &mut found);
            }
            let overrides = me.overrides(&i.file);
            apply_marker_overrides(i.page, &mut found, &overrides);
            Ok(found)
        })
        .await
    }

    /// A region of a page as a PNG in the render cache, about `width_px` wide.
    #[allow(clippy::cast_precision_loss, clippy::many_single_char_names)] // pixel sizes are small; geometry names
    fn region_image(
        &self,
        path: &Path,
        g: &[PageGeom],
        page: u32,
        r: &PageRect,
        width_px: u32,
        colors: Option<&PageColors>,
    ) -> Result<BlobRef, CommandError> {
        let (store, _) = self.renders.as_ref().ok_or_else(|| {
            CommandError::failed(errors::UNREADABLE, "no render cache configured")
        })?;
        let idx = Self::page_index(g, page)?;
        let size = g[idx as usize].size();
        let scale = (width_px.clamp(64, 2400) as f32 / r.width().max(1.0))
            .min(8192.0 / size.width.max(1.0));
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // positive, bounded
        let page_w = (size.width * scale).round() as u32;
        let bmp = self
            .backend()?
            .render(path, idx, page_w)
            .map_err(backend_err)?;
        let s = bmp.width as f32 / size.width.max(1.0);
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let px = |v: f32| (v * s).max(0.0).round() as u32;
        let mut part = crop(&bmp, px(r.x0), px(r.y0), px(r.x1), px(r.y1));
        if let Some(c) = colors
            && let (Some(bg), Some(fg)) = (
                ep_document_core::pdf::hex_color(&c.background),
                ep_document_core::pdf::hex_color(&c.foreground),
            )
        {
            ep_document_core::pdf::recolor(&mut part.rgba, bg, fg);
        }
        let bytes = png(part.width, part.height, &part.rgba)?;
        store
            .put(&bytes[..], MediaType("image/png".into()))
            .map_err(|e| CommandError::failed("render", e))
    }

    #[allow(clippy::many_single_char_names)] // i, g, p, o, r: request, geometry, point, object, rect
    pub(crate) async fn region(
        self: Arc<Self>,
        _cx: Cx,
        i: RegionRequest,
    ) -> Result<RegionHit, CommandError> {
        let path = self.path(&i.file)?;
        let me = self.clone();
        blocking(move || {
            let (g, _) = me.geoms(i.file.hash, &path)?;
            let objs = me.page_objects(&i.file, &path, i.page, true)?;
            let (object, rect) = match (&i.point, &i.rect) {
                (Some(p), _) => {
                    let o = layout::at_point(&objs.objects, p.x, p.y)
                        .cloned()
                        .ok_or_else(|| no_object("nothing here"))?;
                    let r = o.rect;
                    (Some(o), r)
                }
                (None, Some(r)) if i.exact => {
                    let o = objs
                        .objects
                        .iter()
                        .filter(|o| core::iou(&o.rect, r) > 0.9)
                        .max_by(|a, b| core::iou(&a.rect, r).total_cmp(&core::iou(&b.rect, r)))
                        .cloned();
                    (o, PageRect { page: i.page, ..*r })
                }
                (None, Some(r)) => {
                    let o = layout::best_cover(&objs.objects, r).cloned();
                    // Snap to the object when the drag nearly covers it.
                    let rect = o.as_ref().map_or(*r, |o| o.rect);
                    (
                        o,
                        PageRect {
                            page: i.page,
                            ..rect
                        },
                    )
                }
                (None, None) => {
                    return Err(CommandError::InvalidInput {
                        message: "give a point or a rectangle".into(),
                    });
                }
            };
            let a = me.analysis(&i.file, &path)?;
            let text = core::text_in(&a.pages[(i.page - 1) as usize], &rect);
            let image = me.region_image(
                &path,
                &g,
                i.page,
                &rect,
                i.width_px.unwrap_or(800),
                i.colors.as_ref(),
            )?;
            Ok(RegionHit {
                object,
                rect,
                image,
                text,
            })
        })
        .await
    }

    fn find_object(
        &self,
        file: &BlobRef,
        path: &Path,
        r: &ObjectRef,
    ) -> Result<DocObject, CommandError> {
        self.page_objects(file, path, r.page, true)?
            .objects
            .into_iter()
            .find(|o| o.id == r.id)
            .ok_or_else(|| no_object(format!("object {} on page {}", r.id, r.page)))
    }

    pub(crate) async fn equation(
        self: Arc<Self>,
        _cx: Cx,
        i: EquationRequest,
    ) -> Result<Equation, CommandError> {
        let path = self.path(&i.file)?;
        let me = self.clone();
        blocking(move || {
            let (g, _) = me.geoms(i.file.hash, &path)?;
            let object = match (&i.object, &i.number) {
                (Some(r), _) => me.find_object(&i.file, &path, r)?,
                (None, Some(n)) => {
                    let n = n.trim().trim_matches(['(', ')']);
                    me.all_objects(&i.file, &path)?
                        .into_iter()
                        .flat_map(|p| p.objects)
                        .find(|o| o.kind == ObjectKind::Equation && o.number.as_deref() == Some(n))
                        .ok_or_else(|| no_object(format!("equation ({n})")))?
                }
                (None, None) => return Err(CommandError::InvalidInput { message: "give an object or a number".into() }),
            };
            let page = object.rect.page;
            let a = me.analysis(&i.file, &path)?;
            let pt = &a.pages[(page - 1) as usize];
            // The picture is the formula without its number.
            let mut rect = object.rect;
            if let Some(n) = Self::number_box(pt, &object) {
                rect.x1 = rect.x1.min(n.x0 - 1.0);
            }
            let image = me.region_image(&path, &g, page, &rect, 900, None)?;
            let text = layout::clean_math_text(&core::text_in(pt, &object.rect));
            let latex = me.equation_latex(&i.file, &path, &object)?;
            let note = latex.is_none().then(|| {
                "Equations are shown as LaTeX once the formula model is downloaded (Settings → Page models).".to_string()
            });
            Ok(Equation {
                object,
                page,
                latex,
                note,
                image,
                text,
            })
        })
        .await
    }

    pub(crate) async fn table(
        self: Arc<Self>,
        _cx: Cx,
        i: TableRequest,
    ) -> Result<Table, CommandError> {
        let path = self.path(&i.file)?;
        let me = self.clone();
        blocking(move || {
            let object = me.find_object(&i.file, &path, &i.object)?;
            if object.kind != ObjectKind::Table {
                return Err(no_object(format!("{} is not a table", object.id)));
            }
            let a = me.analysis(&i.file, &path)?;
            Ok(tables::table(
                &a.pages[(object.rect.page - 1) as usize],
                &object,
            ))
        })
        .await
    }

    pub(crate) async fn ocr(self: Arc<Self>, cx: Cx, i: FileOnly) -> Result<Ocred, CommandError> {
        let path = self.path(&i.file)?;
        let me = self.clone();
        blocking(move || {
            let (g, _) = me.geoms(i.file.hash, &path)?;
            let a = me.analysis(&i.file, &path)?;
            let mut layers = Vec::new();
            let mut pages = Vec::new();
            let mut words = 0u32;
            for &p in &a.image_only {
                if cx.is_cancelled() {
                    return Err(CommandError::Cancelled);
                }
                let pt = me.ocr_page(&i.file, &path, &g, p)?;
                if pt.words.is_empty() {
                    continue;
                }
                words += u32::try_from(pt.words.len()).unwrap_or(0);
                layers.push((
                    p - 1,
                    ep_document_core::intel::ocr::text_layer(&g[(p - 1) as usize], &pt, "EPocr"),
                ));
                pages.push(p);
            }
            if layers.is_empty() {
                return Err(no_object("no scanned page with recognisable text"));
            }
            let mut bytes = Vec::new();
            ep_document_adapter_lopdf::write_text_layer(&path, &layers, "EPocr", &mut bytes)
                .map_err(|e| CommandError::failed("write_failed", e))?;
            let file = me
                .blobs
                .put(&bytes, MediaType::pdf())
                .map_err(|e| CommandError::failed("write_failed", e))?;
            Ok(Ocred { file, pages, words })
        })
        .await
    }

    pub(crate) async fn furniture(
        self: Arc<Self>,
        _cx: Cx,
        i: FileOnly,
    ) -> Result<Furniture, CommandError> {
        let path = self.path(&i.file)?;
        let me = self.clone();
        blocking(move || {
            let a = me.analysis(&i.file, &path)?;
            // Pictures that are not the paper's: logos and pictures in running heads.
            let images = me
                .all_objects(&i.file, &path)
                .unwrap_or_default()
                .iter()
                .flat_map(|po| &po.objects)
                .filter(|o| o.kind == ObjectKind::PageFurniture)
                .map(|o| o.rect)
                .collect();
            Ok(Furniture {
                lines: a.furniture.clone(),
                images,
            })
        })
        .await
    }

    fn fixes_key(file: &BlobRef) -> Hash {
        cache_key(
            "document.reference_fixes",
            "1",
            &json!({ "file": file.hash }),
        )
    }

    /// Fields of reference entries read by the language model, kept with the file's results.
    pub(crate) fn reference_fixes_of(&self, file: &BlobRef) -> Vec<ReferenceFix> {
        self.renders
            .as_ref()
            .and_then(|(_, index)| index.get(&Self::fixes_key(file)))
            .and_then(|v| serde_json::from_value(v).ok())
            .unwrap_or_default()
    }

    #[allow(clippy::unused_async, clippy::unused_async_trait_impl)] // bus handlers are async
    pub(crate) async fn reference_fixes(
        self: Arc<Self>,
        _cx: Cx,
        i: FileOnly,
    ) -> Result<Vec<ReferenceFix>, CommandError> {
        Ok(self.reference_fixes_of(&i.file))
    }

    #[allow(clippy::unused_async, clippy::unused_async_trait_impl)] // bus handlers are async
    pub(crate) async fn set_reference_fixes(
        self: Arc<Self>,
        _cx: Cx,
        i: SetReferenceFixes,
    ) -> Result<Vec<ReferenceFix>, CommandError> {
        let (_, index) = self
            .renders
            .as_ref()
            .ok_or_else(|| CommandError::failed("no_cache", "this engine keeps no results"))?;
        index
            .put(
                &Self::fixes_key(&i.file),
                &serde_json::to_value(&i.fixes).unwrap_or_default(),
            )
            .map_err(|e| CommandError::failed("io", e.to_string()))?;
        Ok(i.fixes)
    }

    fn overrides_key(file: &BlobRef) -> Hash {
        cache_key(
            "document.link_overrides",
            "1",
            &json!({ "file": file.hash }),
        )
    }

    /// Corrections of links made with the language model, kept with the file's results.
    pub(crate) fn overrides(&self, file: &BlobRef) -> Vec<LinkOverride> {
        self.renders
            .as_ref()
            .and_then(|(_, index)| index.get(&Self::overrides_key(file)))
            .and_then(|v| serde_json::from_value(v).ok())
            .unwrap_or_default()
    }

    fn keep_overrides(&self, file: &BlobRef, all: &[LinkOverride]) -> Result<(), CommandError> {
        let (_, index) = self
            .renders
            .as_ref()
            .ok_or_else(|| CommandError::failed("no_cache", "this engine keeps no results"))?;
        index
            .put(
                &Self::overrides_key(file),
                &serde_json::to_value(all).unwrap_or_default(),
            )
            .map_err(|e| CommandError::failed("io", e.to_string()))
    }

    #[allow(clippy::unused_async, clippy::unused_async_trait_impl)] // bus handlers are async
    pub(crate) async fn link_overrides(
        self: Arc<Self>,
        _cx: Cx,
        i: FileOnly,
    ) -> Result<Vec<LinkOverride>, CommandError> {
        Ok(self.overrides(&i.file))
    }

    #[allow(clippy::unused_async, clippy::unused_async_trait_impl)] // bus handlers are async
    pub(crate) async fn set_link_overrides(
        self: Arc<Self>,
        _cx: Cx,
        i: SetLinkOverrides,
    ) -> Result<Vec<LinkOverride>, CommandError> {
        let mut all = self.overrides(&i.file);
        for o in i.overrides {
            all.retain(|x| x.id != o.id);
            all.push(o);
        }
        self.keep_overrides(&i.file, &all)?;
        Ok(all)
    }

    #[allow(clippy::unused_async, clippy::unused_async_trait_impl)] // bus handlers are async
    pub(crate) async fn clear_link_override(
        self: Arc<Self>,
        _cx: Cx,
        i: ClearLinkOverride,
    ) -> Result<Vec<LinkOverride>, CommandError> {
        let mut all = self.overrides(&i.file);
        match &i.id {
            Some(id) => all.retain(|x| &x.id != id),
            None => all.clear(),
        }
        self.keep_overrides(&i.file, &all)?;
        Ok(all)
    }

    #[allow(clippy::unused_async, clippy::unused_async_trait_impl)] // bus handlers are async
    pub(crate) async fn models(
        self: Arc<Self>,
        _cx: Cx,
        _i: (),
    ) -> Result<Vec<ModelInfo>, CommandError> {
        let dirs = self.models.read().dirs.clone();
        Ok(models::ALL.iter().map(|m| m.info(&dirs)).collect())
    }
}

/// The reference list with the language model's fields filled in where the rules left them empty.
fn fixed(refs: &[Reference], fixes: &[ReferenceFix]) -> Vec<Reference> {
    let mut out = refs.to_vec();
    for f in fixes {
        let Some(r) = out.iter_mut().find(|r| r.index == f.index) else {
            continue;
        };
        if r.authors.is_empty() && !f.authors.is_empty() {
            r.authors.clone_from(&f.authors);
        }
        if r.year.is_none() {
            r.year.clone_from(&f.year);
        }
        if r.title.is_none() {
            r.title.clone_from(&f.title);
        }
    }
    out
}

/// Whether an override is about a place: same page and its box overlaps the quads.
fn at_place(o: &LinkOverride, page: u32, quads: &[ep_types::PageQuad]) -> bool {
    o.page == page
        && quads.iter().any(|q| {
            let r = q.bounds();
            r.x0 < o.rect.x1 && o.rect.x0 < r.x1 && r.y0 < o.rect.y1 && o.rect.y0 < r.y1
        })
}

fn review_of(o: &LinkOverride) -> LinkReview {
    LinkReview {
        id: o.id.clone(),
        verdict: o.kind,
        why: o.why.clone(),
        model: o.model.clone(),
    }
}

/// Corrections of citation markers: a changed marker points at the new entries, a doubted one
/// carries the doubt, an added one is a new marker.
fn apply_marker_overrides(page: u32, markers: &mut Vec<CitationMarker>, all: &[LinkOverride]) {
    for o in all.iter().filter(|o| o.citation && o.page == page) {
        let entries = match &o.after {
            Some(LinkTo::Entries { entries }) => entries.clone(),
            _ => Vec::new(),
        };
        match o.kind {
            OverrideKind::Added => {
                if entries.is_empty() || markers.iter().any(|m| at_place(o, page, &m.quads)) {
                    continue;
                }
                markers.push(CitationMarker {
                    text: o.text.clone(),
                    quads: vec![ep_types::PageQuad::from_rect(&o.rect)],
                    entries,
                    style: ep_document_contract::MarkerStyle::Link,
                    confidence: 0.8,
                    review: Some(review_of(o)),
                });
            }
            OverrideKind::Changed | OverrideKind::Unsure => {
                if let Some(m) = markers.iter_mut().find(|m| at_place(o, page, &m.quads)) {
                    if o.kind == OverrideKind::Changed && !entries.is_empty() {
                        m.entries = entries;
                    }
                    m.review = Some(review_of(o));
                }
            }
        }
    }
}

/// Corrections of mentions, the same way.
fn apply_mention_overrides(page: u32, found: &mut [Mention], all: &[LinkOverride]) {
    for o in all.iter().filter(|o| !o.citation && o.page == page) {
        let Some(m) = found.iter_mut().find(|m| at_place(o, page, &m.quads)) else {
            continue;
        };
        if let (OverrideKind::Changed, Some(LinkTo::Objects { objects })) = (o.kind, &o.after) {
            for (t, obj) in m.targets.iter_mut().zip(objects) {
                t.object = Some(obj.clone());
                t.missing = None;
            }
            m.target = m.targets.iter().find_map(|t| t.object.clone());
        }
        for t in &mut m.targets {
            t.review = Some(review_of(o));
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use ep_document_contract::MarkerStyle;
    use ep_types::PageQuad;

    use super::*;

    fn rect(x0: f32) -> PageRect {
        PageRect {
            page: 3,
            x0,
            y0: 100.0,
            x1: x0 + 40.0,
            y1: 110.0,
        }
    }

    fn marker(x0: f32, entries: Vec<u32>) -> CitationMarker {
        CitationMarker {
            text: "(Dale, 2017)".into(),
            quads: vec![PageQuad::from_rect(&rect(x0))],
            entries,
            style: MarkerStyle::AuthorYear,
            confidence: 0.6,
            review: None,
        }
    }

    fn correction(id: &str, kind: OverrideKind, x0: f32, after: Option<Vec<u32>>) -> LinkOverride {
        LinkOverride {
            id: id.into(),
            kind,
            page: 3,
            text: "Lewis 2019".into(),
            rect: rect(x0),
            citation: true,
            before: None,
            after: after.map(|entries| LinkTo::Entries { entries }),
            model: "qwen3-4b".into(),
            why: "the title fits".into(),
            made_ms: 0,
        }
    }

    #[test]
    fn corrections_change_add_and_doubt_markers_and_go_with_undo() {
        let all = vec![
            correction("a", OverrideKind::Changed, 10.0, Some(vec![1])),
            correction("b", OverrideKind::Added, 300.0, Some(vec![2])),
            correction("c", OverrideKind::Unsure, 150.0, None),
        ];
        let mut ms = vec![marker(10.0, vec![0]), marker(150.0, vec![4])];
        apply_marker_overrides(3, &mut ms, &all);
        assert_eq!(ms.len(), 3);
        assert_eq!(ms[0].entries, vec![1]);
        assert_eq!(
            ms[0].review.as_ref().unwrap().verdict,
            OverrideKind::Changed
        );
        assert_eq!(ms[1].entries, vec![4], "a doubted link stays");
        assert_eq!(ms[1].review.as_ref().unwrap().verdict, OverrideKind::Unsure);
        assert_eq!(
            (ms[2].entries.clone(), ms[2].style),
            (vec![2], MarkerStyle::Link)
        );
        // Another page is not touched; without the corrections (undone) the markers are as found.
        let mut other = vec![marker(10.0, vec![0])];
        apply_marker_overrides(4, &mut other, &all);
        assert!(other[0].review.is_none());
        let mut undone = vec![marker(10.0, vec![0])];
        apply_marker_overrides(3, &mut undone, &all[1..2]);
        assert_eq!(undone[0].entries, vec![0]);
    }

    #[test]
    fn read_fields_fill_only_what_the_rules_left_empty() {
        let entry = |index: u32, authors: Vec<String>, year: Option<String>| Reference {
            index,
            label: None,
            text: "Swedish Wood. Low-rise housing in wood, 2023.".into(),
            authors,
            year,
            year_suffix: None,
            aliases: vec![],
            title: None,
            doi: None,
            arxiv: None,
            url: None,
            page: 3,
            rect: rect(0.0),
        };
        let refs = vec![
            entry(0, vec![], None),
            entry(1, vec!["Dale, V.".into()], Some("2017".into())),
        ];
        let fix = |index: u32| ReferenceFix {
            index,
            authors: vec!["Swedish Wood".into()],
            year: Some("2023".into()),
            title: Some("Low-rise housing in wood".into()),
            model: "qwen3-4b".into(),
            made_ms: 0,
        };
        let out = fixed(&refs, &[fix(0), fix(1)]);
        assert_eq!(
            (out[0].authors.clone(), out[0].year.clone()),
            (vec!["Swedish Wood".to_string()], Some("2023".into()))
        );
        assert_eq!(out[0].title.as_deref(), Some("Low-rise housing in wood"));
        assert_eq!(
            (out[1].authors.clone(), out[1].year.clone()),
            (vec!["Dale, V.".to_string()], Some("2017".into())),
            "the rules' fields stay"
        );
    }
}
