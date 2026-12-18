# Connections between papers: methods, equations and their sources

Date: 2026-12-16 · Status: approved by the founder's request of 2026-12-16 (design talk of
2026-12-15/16) · New engine: **Connections** (`ep-connections-*`) · Plan: Stage E of
`docs/design/plan-2026-12-12-m6-m8.md` (§8b).

## 1. What the founder asked

- An engine that finds **connections between PDFs**, from two papers up to any number. Every
  connection says **what it is for**, and hovering over an edge explains it.
- The engine is **independent** (its own contract, core, adapters and facade). It may use what the
  other engines already make: embeddings, the summaries of a paper, shared words, and the AI
  reading both paragraphs that share them.
- The connection that matters most is the one words do not show. A paper on the **boundary
  element method for Laplace's equation** must connect to a paper on **heat conduction** because
  of the equation: the steady heat equation *is* Laplace's equation.
- **Methods, not only equations, are abstracted.** One method has different names in different
  fields (PCA in statistics, POD in fluids, Karhunen–Loève in signal processing, EOF in climate
  science). The engine says that the method is the same, and names it in both.
- Many papers only **name** a method. So the engine **goes back through the references** (and
  arXiv `.tex` when there is one) to the sources that explain it, and reads them the same way, until
  it reaches the idea and its abstraction.
- **Wikipedia is the first step**: a fast, reliable source for what a method does. The pages are
  not looked up only by "also known as". The engine understands what each page's method solves,
  compares pages with each other and with papers, and does this **section by section and paragraph
  by paragraph**. History, references and similar parts are left out.
- **Sources are always read as well**, whether Wikipedia found a match or not, for accuracy.
- The Wikipedia part comes as **knowledge packs**: a first pack of about **5,000 pages**, then about
  **30,000**. Packs are downloaded **in the app when needed**.
- Later, but not now: the citation graph between papers ("connected papers" style: who cites whom,
  shared references). For now, **methods, equations and what a paper can do** are what makes the
  engine worth having.

## 2. Goals and non-goals

**Goals**
1. A typed, explained edge between two papers whenever they share an equation, a method (whatever
   it is called), a problem, a dataset or a source, with the evidence on both sides.
2. Cross-field links: the same mathematics or the same method under other names is found and
   named.
3. Works for 2 papers or a whole library, incrementally: a new paper is compared with what is
   indexed, never all against all.
4. Every claim on an edge stands on quotes that exist word for word (in a paper, a Wikipedia
   paragraph or a source). If a quote does not exist, the claim is not shown.
5. Works offline with the packs installed and the local model. The network (sources, live
   Wikipedia) is used only when the person allows it, and never for an air-gapped paper.

**Non-goals (now)**
- A citation-graph explorer in the "connected papers" style (later: §13, E11).
- Agreement and contradiction between claims (later).
- Writing anything to Wikipedia, Zotero or any outside service.

## 3. Words used here

| Word | Meaning |
|---|---|
| **Unit** | A section of a paper or a Wikipedia page, with its role. |
| **Paragraph** | The unit of embedding: one prose paragraph (about 70 words on Wikipedia), never a heading, list, table, caption or formula. |
| **Equation signature** | The normal form of an equation, without names or constants, plus its class (§5). |
| **Method card** | A field-neutral description of a method: input, output, objective, computational core, assumptions and steps. Each line has a quote (§6). |
| **Method node** | One method in the **method registry**: a canonical name, all its names, its card, its core equations, its sources and its relations (§7). |
| **Knowledge pack** | A downloadable bundle of Wikipedia pages. It holds paragraphs, vectors, cards, signatures and links (§9). |
| **Source** | A work cited where a method is named, read to understand the method (§8). |
| **Shadow paper** | A source read by the engine but not added to the person's library. |
| **Edge** | A typed connection between two papers (or between a paper and a method node) with evidence and an explanation (§10). |

## 4. The engine

### 4.1 Place and crates

- `ep-connections-contract`: the types and commands.
- `ep-connections-core` (pure, no I/O), with these modules:
  - `signature` (equations)
  - `card` (method cards: section map, reduce, quote checks)
  - `registry` (method nodes and their merging)
  - `channels/*` (candidate finders)
  - `fuse` (scores, calibration, edge types)
  - `explain` (verifier input and output, quote checks)
  - `pack` (pack reading and validation)
  - `graph` (edges, incremental updates)
- `ep-connections-adapter-store`: the engine's tables (through the workspace store conventions)
  and the pack files on disk (memory-mapped vectors).
- `ep-connections`: the facade (bus commands, background work).

It sits **above** Document, Understanding, Knowledge, Inference and Workspace in the engine order
(`cargo xtask arch-check`), and talks to them **only through their contracts over the bus**:

| It needs | From | Contract |
|---|---|---|
| Sections with roles, and passages with their place on the page | Knowledge | `knowledge.passages`, `knowledge.index_paper` |
| Formulas as LaTeX/MathML, with page and box | Document | the intel formula and object commands |
| Reference entries with DOIs, and citation markers linked to entries (A2, A3) | Document | the intel references and mentions commands |
| Symbols, glossary, units and the methods card (C8) | Understanding | `understanding.*` |
| Embeddings and model calls (with the Local / API / Hybrid routes, C3) | Inference | `inference.embed`, `inference.chat` |
| Open scholarly metadata, abstracts, open-access text, arXiv source, Wikipedia pages | Knowledge (scholar adapter: one HTTP client, rate limits, cache, network gate, Replay) | new commands (§8.4) |
| Storage of shadow papers' files | Workspace | `workspace.*` |

All network access goes through the knowledge engine's one HTTP client. So the network switch,
the air-gap switch (C3) and recorded-response tests stay in one place.

### 4.2 The pipeline

```
paper ─► 1 profile ─► 2 resolve methods ─► 3 candidates (channels) ─► 4 fuse & type
          (units,        (registry → pack →      (equation, method,        (calibrated,
           paragraphs,    sources, always)        meaning, words, refs,     mutual top-k)
           equations,                             quantities, data)              │
           cards)                                                                ▼
                                                     6 store graph ◄── 5 verify & explain
                                                     (incremental)      (section by section,
                                                                         quotes checked)
```

## 5. Equation signatures (deterministic)

**Input.** The formulas of a paper (Document intel, LaTeX and MathML) and the `<math>` LaTeX of
Wikipedia pages. These are parsed with the Understanding parsers (`latex.rs`, `mathml.rs`).

**Normal form.**
1. **Names out.** The unknown field becomes `f`, coordinates become `x_i`, time becomes `t`,
   parameters become `c_k` (by role: what is differentiated, what it is differentiated by, what is
   constant). `T`, `u`, `φ`, `ψ` and `p` in the same role give the same form.
2. **Operators named.** The forms `∂²/∂x²+∂²/∂y²(+∂²/∂z²)`, `∇²` and `Δ` become `Lap`.
   Likewise `∇·` → `Div`, `∇` → `Grad`, `∂/∂t` → `Dt`, `∂²/∂t²` → `Dtt`, `∫_∂Ω … dS` →
   `BoundaryInt`, `Σ` → `Sum`, `A v = λ v` → `Eig`, `min ‖·‖²` → `LeastSq`, and so on. The table of
   forms is versioned in the core.
3. **Constants folded.** Positive constant factors become `c`, and the sides are ordered: `ρc_p
   ∂T/∂t = k∇²T + q` → `Dt f = c·Lap f + s`.
4. **Special cases recorded.** "Steady" (`Dt f = 0`, or no `t`), "no source" (`s = 0`) and
   "linear" each give a reduced form. The steady heat equation reduces to `Lap f = 0`, which is
   also Laplace's equation. Both forms are kept, so the match is found and explained ("steady state
   of the heat equation").

**Class.**
- Order and linearity.
- Type: elliptic, parabolic or hyperbolic.
- Steady or transient.
- Boundary conditions, when written nearby: Dirichlet, Neumann or Robin.
- **Family**, a versioned list: Laplace, Poisson, Helmholtz, diffusion/heat, wave,
  advection–diffusion, Navier–Stokes, Stokes, Maxwell, Schrödinger, elasticity, eigenproblem, least
  squares, linear system, ODE IVP, integral equation (Fredholm), … with unknown kept as unknown.

**Comparison.**
- The exact normal form gives a hash, for an index lookup.
- Close forms are compared by **tree edit distance** on the operator trees, normalised by size.
- The family and the reduced forms give matches across steady/transient and source/no-source
  variants, with the reason named.

**Done when:** unit tests per family. For example: heat (transient, steady) → Laplace. Poisson
with `s=0` → Laplace. Helmholtz `k=0` → Laplace. `T`/`u`/`φ` give the same form. `∇²`, `Δ` and the
sum of second derivatives give the same form. Two unrelated equations are not matched.

**Built (E2, 2026-12-16).** `engines/connections/core/src/signature/`, table version 1, described
in the contract (*Equation signatures*). The core reads LaTeX itself: a core may use only its own
contract, so the Understanding parsers serve the facade (E3), which hands formulas over as LaTeX.
Constants all fold to `c`, also 1, so a dimensionless form matches a dimensional one. Boundary
conditions come with E3, from the text around the equation.

## 6. Method cards (section by section)

**Fields.** Every field is a short sentence in neutral words, and every field carries a quote and
the paragraph it comes from:

- **Problem:** what is solved (for example, "steady linear elliptic PDE on a 2-D domain").
- **Input** and **Output**.
- **Objective:** what is minimised or maximised, or what condition is met.
- **Computational core:** the key operation, such as an eigen-decomposition of a covariance, a
  boundary integral with a Green's function, or a recursive Bayesian update.
- **Core equations:** their signatures (§5).
- **Assumptions:** linear, stationary, Gaussian, homogeneous, …
- **Steps:** an algorithm as steps with fixed verbs: discretise, project, assemble, solve, update,
  iterate until, sample, decompose.
- **Names:** what this text calls the method, and other names it gives.
- **Fields of use:** where the text says it is used.

**Built by sections, never a whole text at once.**
1. **Section roles.**
   - Papers already have roles (`knowledge/split.rs`).
   - Wikipedia headings are mapped: lead → problem/purpose; *Definition / Formulation / Theory /
     Derivation* → objective, core equations, assumptions; *Algorithm / Method / Procedure /
     Computation* → steps, input, output; *Applications / Uses* → fields of use, names; *Relation
     to … / Variants / Generalizations / Special cases* → relations (§7).
   - *History, References, External links, Further reading, Notes, Bibliography, Software,
     Implementations* are skipped.
2. **Map.** The model reads **one section** (long sections in overlapping windows; formulas kept as
   LaTeX) and fills only the fields that section can fill, each with a quote from that section.
3. **Reduce.** Partial cards are merged deterministically (a field keeps its strongest quote and
   its alternatives are listed). One short model call is made only when two sections disagree.
4. **Check.** Every quote must exist word for word in its section. A field whose quote does not
   exist is dropped, never shown.

**One way for every kind of text.** Papers, Wikipedia pages and sources all go through the same
section → partial card → card steps.

**Done when:** Replay tests of map and reduce. A golden set of 30 method sections (papers and
Wikipedia) where every shown field's quote exists, and the fields agree with the hand-made labels
at ≥ 0.8.

## 7. The method registry

A **method node** holds:
- a canonical name;
- all names, each with the field it is used in and where that name was seen;
- the merged card;
- the core signatures;
- the sources (pack pages, shadow papers, the person's papers);
- its relations to other nodes: **equivalent**, **special case of**, **generalisation of**,
  **variant of**, **same family**.

- **How nodes are found and merged.** A method mentioned in a paper becomes a candidate. It is
  joined to a node when enough **independent** signals agree (§10.2):
  - card meaning (embedding of the neutral card);
  - core equation signature;
  - step skeleton;
  - names (aliases, redirects, "also known as", `abbreviations.rs`, `glossary.rs`);
  - the model's section-by-section verdict.

  If only the meaning agrees, the relation is *same family*, never *equivalent*.
- **Names learnt from texts.** Phrases like "also known as", "a.k.a.", "equivalent to", "in the …
  literature called" and "referred to as" add a name to a node, with the quote. Wikipedia redirects
  and Wikidata aliases are names too. Wikidata `P279` (subclass of) suggests *special case of*. Its
  `P460` (said to be the same as) is used when present; it is rare (§14).
- **The registry is shared.** One node serves every paper, so each method is resolved once. It
  grows with every paper and every pack.
- **One node, many papers.** Papers connect to method nodes, and two papers on one node (or on two
  *equivalent* nodes) get a *same method* edge. The graph stays readable with thousands of papers.

## 8. Resolving a method: the pack first, the sources always

For every method a paper uses or names (from its method section, its methods card C8 and its
citation markers at method names):

### 8.1 The ladder

| Step | What | Network |
|---|---|---|
| 0 | **Registry and library.** The method is already a node, or another paper of the library explains it. | no |
| 1 | **Knowledge packs (Wikipedia).** The paper's method paragraphs and card are embedded. The nearest **paragraphs** of the installed packs are found (by meaning), together with the nearest **signatures**, names and **cards already made** (§9.7). For the best one or two pages, the model reads the paper's paragraph against **one page section at a time**, in order of nearness, and writes a short note for each section (*agrees because …*, *differs because …*, *unrelated*), each with a quote. It stops early when two strong sections (formulation and algorithm) agree. The notes give the relation to the page's node. | no |
| 1b | **Live Wikipedia**, when no pack page matches and the network is allowed: the page is fetched, cut into sections and paragraphs, embedded on this computer and added to the **personal pack** (§9.4). | yes |
| 2 | **Sources, always.** The work cited **at the place the method is named** (A3 links the marker to its reference entry) is read: first its metadata and abstract (OpenAlex, Crossref, Semantic Scholar, by DOI), then, if that is not enough for the card, its open-access text (arXiv `.tex` first, then an open PDF via Unpaywall, Europe PMC or Semantic Scholar). Only its method sections are read (§6). | yes |
| 3 | **Back to the origin.** If that source only names the method too, its own citation at that name is followed, up to **depth 2** by default (3 at most). The walk stops at the **origin**: the work that introduces the method ("we propose", "we introduce", "in this paper a new …"), usually the oldest and most cited one on the path. | yes |
| 4 | **Search, when nothing is cited.** The method's names (never the paper's text) are searched in Wikipedia, arXiv and Semantic Scholar. The best hits go through steps 1b and 2. | yes |

**The pack and the sources together.**
- Wikipedia gives the fast general picture. Sources give the method as this paper means it.
- If they agree, the node's confidence rises, and the edge shows both as evidence.
- If the source shows a **variant** or a **special case** of the Wikipedia method, the relation
  says so.
- If they disagree, the source wins for this paper, and the difference is noted on the node.

**Without the network,** steps 0 and 1 still work. The edge then says *from Wikipedia (pack)
only*.

### 8.2 Rules that keep it feasible

- **Targeted, never the whole bibliography.** Only the reference at a method's name is followed,
  not all 30–50 references of a paper.
- **Once per method.** A source read for a method is kept as a shadow paper with its card. Every
  later paper naming the method reuses it.
- **Limits.**
  - At most 3 sources per method per step.
  - Depth 2 by default.
  - A daily download budget, 300 MB by default, set in Settings.
  - The rate limits of the scholar client: arXiv one request in 3 s, Semantic Scholar one per
    second, the others about eight per second.
- **Checks.**
  - A source is used only if the method's name (or one of its names) occurs in it, or its card
    matches the mention's context.
  - A DOI that resolves to a different title (similarity < 0.8) is dropped.
- **Paywalled works** give only their abstract. **Books** (no open text) rely on the pack and on
  other sources that cite them.
- **Background.** All of this runs in the §4.2 queue, gives way to a person, and survives a
  restart.

### 8.3 Shadow papers

- They are stored apart from the library: in the workspace, in their own folder, not listed in the
  library.
- Each one keeps its metadata, the open file, its sections, its card and **why it was read**: which
  method, from which paper, at which citation.
- The person can see them in a method node, open them, and *Add to library*.

### 8.4 New knowledge commands (scholar adapter)

| Command | What it returns |
|---|---|
| `knowledge.scholar_work { doi \| arxiv \| title }` | `Work` with the abstract |
| `knowledge.open_text { work }` | `{ kind: tex \| pdf, file }`, or `not_open_access` |
| `knowledge.wiki_page { title \| query }` | sections, paragraphs and `<math>` of a page, its revision id and its redirects |
| `knowledge.wiki_entity { qid }` | aliases, `P279`, `P460`, `P2534` |

All of them are network-gated, cached, and tested with recorded responses. The arXiv source
download is the same mechanism as D3. The two steps share it, so D3's parsing of the source is
reused.

## 9. Knowledge packs

### 9.1 What a pack holds

One folder per pack, versioned, read only:

```
manifest.toml   id, name, version, scope (categories and rules), page count, paragraph count,
                built_at, wikipedia dump/revision date, embedder id and dims, card model id,
                signature table version, licence (CC BY-SA 4.0) and attribution text, SHA-256 of each file
pages.jsonl     title, page id, revision id, URL, Wikidata id, sections (title, role, kept/skipped),
                redirects, aliases
paragraphs.zst  paragraph text (zstd), with page, section and order
vectors.f16     one vector per paragraph (f16, memory-mapped; ADR-008: int8 lost recall)
signatures.bin  equation signatures of the page formulas, with page and section
links.jsonl     links between pack pages and relation sentences ("is a special case of", "is equivalently …")
```

### 9.2 The first pack: Core, about 5,000 pages

- **Scope.** English Wikipedia pages that **are** a method, an algorithm, an equation or a model.
  They are taken from the category trees below (depth ≤ 3) and kept only when at least one of these
  holds:
  - the Wikidata *instance of* is an algorithm, method, equation, model, numerical method,
    statistical method or partial differential equation (and their subclasses);
  - the page has ≥ 3 `<math>` formulas and a *Formulation*-, *Algorithm*- or *Method*-like section.

  Category trees: *Numerical analysis*, *Numerical differential equations*, *Partial differential
  equations*, *Equations of physics*, *Optimization algorithms and methods*, *Statistical methods*,
  *Machine learning algorithms*, *Algorithms* (mathematical parts), *Signal processing*,
  *Computational fluid dynamics*, *Finite element method*, *Integral transforms*, *Linear
  algebra* (numerical parts), *Stochastic processes*, *Estimation theory*, *Control theory*,
  *Heat transfer*, *Electromagnetism* (equations and methods).

  The exact count is measured by the pack builder. The target is about 5,000 pages.
- **Paragraphs.** History, References, See also, External links, Further reading, Notes,
  Bibliography, Software and Implementations are skipped. So are paragraphs under 120 characters,
  lists, tables, captions and templates. Formulas are not embedded: they go to `signatures.bin`.
- **Measured on 10 method pages (2026-12-16)**, after the skips:

  | Page | Paragraphs | Words |
  |---|---|---|
  | Proper orthogonal decomposition | 7 | 345 |
  | Boundary element method | 10 | 1,341 |
  | Simulated annealing | 28 | 3,040 |
  | Kriging | 47 | 3,612 |
  | Laplace's equation | 65 | 3,485 |
  | Finite element method | 69 | 5,242 |
  | Backpropagation | 75 | 4,996 |
  | Heat equation | 89 | 6,110 |
  | Principal component analysis | 120 | 10,954 |
  | Kalman filter | 178 | 9,975 |

  The mean paragraph is about 71 words. The famous pages are long; the long tail is short (7–10
  paragraphs). So about **25 paragraphs per page** is assumed for the whole pack: about **125,000
  paragraphs** for 5,000 pages.
- **Size (estimate, to be measured).**

  | Part | Core (5,000 pages) |
  |---|---|
  | vectors, 384 dims, f16 | ~96 MB |
  | vectors, 768 dims, f16 | ~192 MB |
  | paragraphs (zstd) | ~20 MB |
  | signatures, links | ~5 MB |
  | **total** | **~120–220 MB**, depending on the embedding model |

  The exact scan over 125,000 vectors is a few milliseconds (ADR-008: 6 ms for 100,000 × 384).
  No approximate index is needed.

### 9.3 Later: about 30,000 pages, as packs by field

- Rather than one large pack, the second stage adds **field packs**, each a few thousand pages:
  *Fluids and CFD*, *Heat and mass transfer*, *Solid mechanics*, *Electromagnetics and waves*,
  *Statistics*, *Machine learning*, *Signal and image processing*, *Control and estimation*,
  *Optimisation*, *Quantum and statistical physics*, *Chemistry and kinetics*, *Biology models*,
  ….
- Together with Core they cover about 30,000 pages: roughly 0.8–1.3 GB at f16, depending on the
  embedding model. Nobody needs them all.
- Packs may overlap. A page found in two packs is read once (by page id and revision).
- Above about 1 million vectors, the approximate adapter of ADR-008 is used. 30,000 pages are
  about 750,000 vectors, so the exact scan still holds.

### 9.4 The personal pack

Pages fetched live (step 1b) are cut, embedded and carded **on this computer**. They are stored as
a personal pack of the same format. So the coverage grows with what the person reads, without
large downloads.

### 9.5 In the app

- **Settings → Knowledge packs.** The list shows each pack: name, fields, pages, size, version,
  state (installed / available / downloading %), *Download*, *Remove*, *Update*.
- **Optional components.** Packs are optional components (plan §4.1): a pinned SHA-256, a disk
  check first, pause and resume, and a clean-up on failure.
- **Asked when needed.** The first time the engine meets a method that no installed pack covers,
  and a field pack covers it, a §4.1 pop-up offers that pack. *Not now* keeps the engine working
  with sources and the personal pack.
- **Updates** download only the changed pages (by revision id). Cards and vectors are rebuilt only
  for paragraphs whose text hash changed.
- **Attribution.** Every Wikipedia quote shown in the app names its page and links to it (CC BY-SA
  4.0). The manifest carries the licence.

### 9.6 Building packs: `cargo xtask wiki-pack`

This is a developer tool, not run in the app.

1. **Select.**
   - Category trees through the Wikipedia API, with Wikidata classes.
   - Rate-limited, with a generic client name.
   - Batched: up to 500 category members, 50 page texts and 50 Wikidata entities per request, so
     Core needs about 500–1,000 requests: 15–60 minutes at one request every 1–3 s (estimate).
   - It retries after HTTP 429. A sample run on 2026-12-16, one page per request, met the rate
     limit after 10 pages, so the builder waits as asked and goes on where it stopped.
2. **Fetch.** The wikitext with revision ids. The cache is kept between runs.
3. **Cut.** Into sections and paragraphs, and extract the `<math>` formulas.
4. **Embed** the paragraphs with the chosen embedding model.
5. **No cards.** Method cards are not built when the pack is built: they are made in the app when
   needed (§9.7). The builder needs no language model, and a pack is ready in about 1–2 hours
   (download, then embedding on a processor).
6. **Sign** the formulas (§5).
7. **Link** the pages, and extract relation sentences.
8. **Write** the files, the manifest and the checksums.

Every run of steps 1–2 is a download, and is started only with the founder's yes.

### 9.7 Method cards: made when needed, kept (decided 2026-12-16)

Cards are **not** built ahead for every pack page. They are made **in the app, when a paper needs
them**, and kept.

- **What finds candidates without cards.** The pack carries paragraph vectors, equation
  signatures, names (titles, redirects, aliases) and links between pages. None of them needs a
  language model. These are enough to find the few pages that may be a paper's method.
- **When a card is made.** Only for those few pages (about 2–5 per method) and for the paper's own
  method sections, section by section (§6). The card is stored in the engine's tables, keyed by
  (page id, revision id, card model, prompt version) or (paper, section text hash, model, prompt
  version).
- **Reused.** A card made for one paper serves every later paper that meets the same method, so
  the cost falls as the library grows. The method registry (§7) merges cards from pack pages,
  sources and papers into one node.
- **Kept up to date.**
  - A new source or paper adds to a node's card, and the node is merged again.
  - A pack update changes a page's revision, so only that page's card is made again, the next
    time it is needed.
  - A new card model or prompt makes cards again only when they are next used.
- **Cost.** A few model calls per new method, in the §4.2 background queue. They are never
  30,000 at once.
- **Warming (optional).** When the computer is idle and on power, the engine may make cards for
  the pages next to methods already in the registry (their links and nearest pages). This lets the
  *Abstract* channel (§10.1) find analogies between pages that no paper has reached yet. It is off
  on battery, and it stops when a person works.
- **Possible later.** A small set of ready cards for the most common methods (a few hundred),
  shipped with a pack. It is added only if measurement shows cold starts are too slow.

### 9.8 The builder before the first download (2026-12-16)

The founder asked for the builder to be ready and tested before the Core pages are downloaded. So
this part of E6 is built ahead of E3–E5. It downloads nothing by itself.

- **Where the parts live.**
  - The pack format (manifest, page, paragraph, formula and link records) is in the contract, as
    `PACK_FORMAT` 1.
  - Cutting a page is in the core (`pack`): sections with their roles (§6), paragraphs, formulas
    and relation sentences. It is pure, so the personal pack (§9.4) uses the same code in the app.
  - Writing and reading a pack folder is the adapter `ep-connections-adapter-pack`. The reader
    checks every SHA-256 of the manifest and finds the nearest paragraphs by an exact scan.
  - Selecting and fetching pages, and embedding, are in `cargo xtask wiki-pack`.
- **The scope is a file.** `engines/connections/packs/core.toml` holds the category trees, the
  depth, the words that mark a method class in Wikidata, the formula and section rules and the
  target page count. The rules are tuned there, not in code (§14.4).
- **Wikidata classes by their labels.** A page is a method when the English label of one of its
  *instance of* classes contains a scope word (algorithm, method, equation, model, …). Labels are
  used rather than a list of Q-ids, so subclasses such as *iterative method* count too.
- **Steps of the tool.**

  | Step | What it does | Network |
  |---|---|---|
  | `plan` | Shows the scope and estimates the requests and time. | no |
  | `select` | Walks the category trees, then in two stages (below): the Wikidata class and short description of every title, and the full text only of the candidates. Keeps the pages the rules keep and writes `selected.jsonl` with each page's reason, `dropped.tsv` and a report with the titles of each tree. | only with `--network` |
  | `build` | Cuts, signs the formulas (§5), embeds the paragraphs, links the pages and writes the pack. | no |
  | `sample` | `select` and `build` on the hand-written pages in `fixtures/packs/sample/`. | no |
  | `check` | Opens a pack, checks every hash and the counts, and asks each page for its own nearest paragraph. | no |

  Without `--network`, `select` answers only from its cache and stops at the first request it has
  not seen. So a download always needs the flag, given after the founder's yes.
- **Being polite to Wikipedia.** One request at a time, at least 1.5 s apart, a generic client
  name, `maxlag=5`, and every `continue` followed. HTTP 429 and `maxlag` answers wait for
  `Retry-After` (else 30 s, doubled up to 5 minutes) and go on. Every answer is cached by its
  URL, so a stopped run starts again where it stopped.
- **Embedding.** The tool starts the pinned `llama-server` (`.natives/llama-cpp-cpu`) with
  `--embedding` on 127.0.0.1 with a key, sends batches of 32 paragraphs (with the model family's
  passage words, as the app does), and stores unit-length vectors as f16. `--embedder fake` gives
  repeatable vectors from the text, for tests.
- **Two differences from §9.1, until decided.**
  - Paragraphs are `paragraphs.jsonl`, not zstd: the `zstd` crate is a download, waiting for a
    yes. At about 125,000 paragraphs this is about 60 MB instead of 20 MB.
  - Formulas are `formulas.jsonl` (LaTeX, normal form, hash, family), not `signatures.bin`. They
    are small, and the text form can be read and checked by hand.
- **Tests.** Cutting, roles and relation sentences on hand-written wikitext; the selection rules;
  the API answers and the 429 wait with a fake transport (no network); a pack written, reopened,
  searched and refused when a byte changes; and the whole `sample` run with the fake embedder.
  The sample pages are written for these tests, not copied from Wikipedia.
- **Measured on the sample (2026-12-16).** 8 titles in 4 categories (one below the depth, not
  reached): 6 pages kept (4 by Wikidata class, 2 by formulas), 2 left out by title. 19
  paragraphs (758 words), 12 formulas (6 signed: 4 Laplace, 1 diffusion, 1 eigenproblem), 19
  links (5 with a relation sentence). With the local `e5-small-v2` (384 dims) through
  `llama-server` on the processor, the 19 paragraphs took 0.5 s; at that rate the ~125,000
  paragraphs of Core take about an hour, as §9.6 estimated. Every page found its own paragraph
  first, and the nearest other page was the expected one: heat ↔ Laplace, PCA ↔ POD, BEM →
  Laplace.
- **First trial download (2026-12-16, with the founder's yes).** `select --network --limit 50`:
  4 requests, the first 50 titles of *Numerical analysis*. 7 titles were redirects (5 to pages
  already listed), 1 was left out by title, 44 pages were read: 27 kept (14 by class, 13 by
  formulas), 17 left out. Built with `e5-small-v2`: 417 paragraphs (about 15 a page, 24,505
  words), 1,166 formulas, 601 links (13 with a relation sentence), 0.7 MB, embedding 11.8 s
  (28 ms a paragraph). Every hash and page checked.
  - One paragraph was 667 tokens, longer than the model's 512 even after the 1,500-character
    cut, which is too generous for formulas. The builder now cuts only that paragraph, by the
    share the server reports, and counts it in the report (1 here). A longer paragraph is
    embedded by its beginning, as the app's search does.
  - At this rate the whole Core is about 5,000 × 15 = 75,000 paragraphs, about 35 minutes of
    embedding and about 130 MB, below the §9.2 estimate.
  - Only 50 formulas were signed. Most of the rest are definitions and algebra, which have no
    family. Some are lost to markup the E2 reader does not read yet (`\begin{align}`, `\left`,
    `\,`, `\displaystyle`); that is E2 work, not the builder's.
  - The rules left out pages a person would keep: *Differential-algebraic system of equations*
    (42 formulas) and *Condition number* (58) have no section the roles call a formulation or an
    algorithm, and *Boole's rule* has the class *Newton–Cotes formula*. These are tuned in the
    scope file before the full run (§14.4).
- **Rules tuned on the trial (2026-12-16).** The 45 pages read were judged by hand. The
  formulation-or-algorithm-section rule kept six pages that are no method (*Numerical
  analysis*, *Approximation theory*, *Catastrophic cancellation*, *Bernstein's constant*,
  *Butcher group*, *Approximation error*) and missed three. It is replaced:
  1. a Wikidata class names a method kind, **as a word** (plurals too), now with *rule*,
     *formula* and *quadrature*; or
  2. at least `min_formulas` formulas, **and** the title or what the first sentence says the
     page is ("X is a numerical method for …", the words after its first *is* or *are*) names a
     method kind from `lead_words`, **unless** that sentence makes it a field (`field_phrases`:
     *the study of*, *concerned with*, …).

  On the same 45 pages the tuned rules keep 22 (15 by class, 7 by formulas) and agree with the
  hand judgement on every page; borderline pages kept are *Calderón projector* (an operator of
  boundary element methods) and *Chebyshev nodes* (interpolation points). Rebuilt: 314
  paragraphs, 952 formulas, 418 links, 0.5 MB, 9.2 s of embedding.
  - The trial also showed bold and italic marks left in 63 paragraphs when no other markup
    followed them on the line; the cutter now reads such text whole.
  - The rules are tested with these cases in words written for the test, so a later change of
    the scope file that breaks them fails `cargo test -p xtask`.
- **The first full walk (2026-12-16) and two stages.** The walk at depth 3 had met 55,598 titles
  in 1,550 categories when a name lookup failed (`en.wikipedia.org` not resolved), and it was not
  finished: more than ten times the target, from broad trees such as *Algorithms* and
  *Electromagnetism*. Fetching the text of every title would have been over 1,100 large requests
  (about 800 MB) before any rule ran. With the founder's choice:
  - **Broad trees go two levels deep.** The scope's `broad` trees use `broad_depth` (2); the
    others keep `depth` (3). The report gives the titles met in each tree, so the next tuning
    can see which tree brings what.
  - **Stage A, cheap, for every title:** the page id, its Wikidata item and its short
    description (`pageprops`, 50 titles a request, no text), then the items' classes. A title is
    a **candidate** when a class names a method kind (rule 1), or when its title or short
    description names a method kind from `lead_words` and the description does not make it a
    field.
  - **Stage B, only for candidates:** the full text, cut, and the rules of the trial (§9.8 above)
    decide as before. Titles left out in stage A are listed in `dropped.tsv` with
    `stage A: …`.
  - A page whose title, class and short description all miss is lost even if its first sentence
    would have named a method. The short description is written to say what a page is, so the
    loss is expected to be small; it is measured on the trial's 45 pages.
  - **Measured on the trial (2026-12-16):** 23 of 44 pages passed stage A, so half the texts
    were fetched. 20 pages are kept; the 2 lost against one stage are the two borderline pages
    named above (*Calderón projector*, *Chebyshev nodes*). The hard cases of the trial
    (differential-algebraic equations, adaptive step size, Boole's rule) are still kept.
- **Not done before the download.** The pack in Settings, its §4.1 download and the engine's use
  of packs (resolving methods, §8) stay in E6 and later steps. The embedding model is still open
  (§14.1): the pack records its model, so Core can be rebuilt from the cache with another one
  without downloading again.

## 10. Finding, typing and explaining connections

### 10.1 Channels (candidate finders)

Each channel works on its own, gives a score and **a reason with evidence**:

| Channel | Finds | Evidence |
|---|---|---|
| **Equation** | the same or a close signature, or the same family through a reduction (steady → Laplace) | the two formulas, with their places |
| **Method** | the same method node (or equivalent nodes), whatever each paper calls it | the two method paragraphs, the node, its names, the pack page and sources |
| **Meaning** | close paragraphs of the same role (method ↔ method, problem ↔ problem) | the two paragraphs |
| **Abstract** | close **method cards** (field-neutral), the cross-field analogy | the two cards' lines with their quotes |
| **Words** | shared rare terms (IDF over the library and the packs), and symbols with the same meaning (glossary) | the terms, with their uses |
| **Quantities** | the same physical quantities and dimensions (`units.rs`): temperature, potential, flux, … | the symbols and units |
| **Data and tools** | the same dataset, software, benchmark or reference genome (C8 methods card) | the lines of both cards |
| **Sources** | the same source behind a method, or one paper cites the other | the reference entries |

### 10.2 Fusion

- **Calibrated scores.** Each channel's score is calibrated on the golden pairs (§12) and
  normalised **per paper** (a z-score against that paper's other candidates). Papers that would
  connect to everything are damped this way.
- **Mutual top-k.** A pair is kept only when each paper is in the other's top *k*, with *k* = 10
  by default.
- **Independent signals.** The confidence counts how many independent channels agree. Meaning
  alone never gives more than *related*.

### 10.3 Edge types

| Type | When |
|---|---|
| **Same equation** | signatures match, or match after a named reduction |
| **Same method, other names** | one method node or equivalent nodes, with different names in the two papers |
| **Same method** | one node, same name |
| **Special case / generalisation** | node relation |
| **Method applied to the problem of** | A's method node ≈ B's problem's method; for example, A develops BEM for Laplace and B solves steady conduction |
| **Same problem** | the problem fields of the cards match |
| **Cross-field analogy** | cards close, the fields of use differ, and no stronger type applies |
| **Shared data or tools** | data and tools channel |
| **Shared source / cites** | sources channel |
| **Related** | only meaning or words |

### 10.4 Verification and the hover explanation

1. **Check.** Before an edge is shown (in the background, or on first hover), the model reads the
   evidence **pair by pair and section by section**: a paragraph of A with a paragraph of B, the
   pack page section, or the source section. It returns `{ relation, one sentence, confidence }`
   or *unrelated*. This uses the narrow-judge mechanism (`knowledge/judges`, A6).
2. **Quotes.** The sentence may use only the quotes it was given, and every quote is checked word
   for word. An edge whose explanation fails the check keeps its type but shows the evidence
   without a sentence.
3. **Hover card.** It shows:
   - the type, with the colour of its type;
   - the one sentence, for example: *"Both solve Laplace's equation: A with boundary elements, B
     as the steady state of heat conduction."*;
   - the two quotes, each with **Go** (opens the paper at the place);
   - the method node, with its names in each paper;
   - the evidence sources, with badges (Wikipedia pack, source paper, the paper itself);
   - the strength of each channel.
4. **Cache.** Explanations are cached by the evidence, the model and the prompt version.

### 10.5 Scale

- Each channel has an index: vectors (exact scan, ADR-008), signature hashes and families, node
  ids, terms and DOIs. A new paper is looked up in the indexes, never compared with all papers.
- The cost is about linear in the number of new papers. Verification is lazy (on hover, or in
  the background for the strongest edges first).
- **Rebuilds.** A change of the embedding model rebuilds the vectors only. A change of the card
  model or the prompt rebuilds the cards only (by section hash). A change of the signature table
  rebuilds the signatures only.

## 11. Commands, storage and interface

### 11.1 Commands (sketch for `engines/connections/CONTRACT.md`)

| Command | Input → Output | Permission |
|---|---|---|
| `connections.profile_paper` | `{ paper, force }` → `Profile { units, paragraphs, equations, methods, made_ms }` | create |
| `connections.status` | `{ papers? }` → progress of profiles, resolving and verifying | read |
| `connections.graph` | `{ papers?, collection?, kinds?, min_confidence? }` → `{ nodes, edges }` | read |
| `connections.related` | `{ paper, limit? }` → `[Edge]`, the strongest first | read |
| `connections.edge` | `{ id }` → `Edge` with its evidence and explanation (verified now if needed) | read |
| `connections.methods` | `{ paper }` → `[MethodUse { node, name_here, place, sources }]` | read |
| `connections.method` | `{ node }` → `MethodNode` (names, card, equations, relations, sources, papers) | read |
| `connections.trace` | `{ node \| method_use }` → starts or continues the source ladder (§8) for it | create · network |
| `connections.packs` | `null` → `[PackInfo]` | read |
| `connections.pack_install` / `pack_remove` / `pack_update` | `{ id }` → `PackInfo` (through the §4.1 downloader) | create · network |

Error kinds: `no_profile`, `no_pack` (and nothing else to resolve with), `network_off`,
`air_gapped`, `not_open_access`, `source_failed`, and those of the engines used.

### 11.2 Storage

- **The engine's own tables** (ADR-010 project folder):
  - `profile` (paper, version, made)
  - `unit` / `paragraph` (paper or pack page, role, text hash, vector ref)
  - `equation` (paper, page, box, signature, family)
  - `method_use` (paper, place, name, node)
  - `method_node`, `node_name`, `node_relation`
  - `shadow_paper` (why read)
  - `edge` (a, b, type, confidence, channel scores)
  - `evidence` (edge, side, place, quote)
  - `explanation` (edge, model, prompt version, text)
- **Packs** live in the app's data folder, outside the project, shared by all projects.
- **Export and privacy.** Nothing about the person's papers goes into a pack, and packs are never
  uploaded.

### 11.3 Interface

These follow the design language: Light and Dark, the `e2e/layout.mjs` parts, and English only.

- **Connections view.** Opened from the library selection, a collection, or *Connections* in the
  paper menu.
  - Papers are nodes. Method and equation nodes can be shown on request.
  - Edges are coloured by type.
  - Filters: types, a minimum confidence, papers only or with methods.
  - Hover gives the card of §10.4. A click on a node opens the paper; a click on a method node
    opens its card.
  - The graph drawing is the app's own (SVG/canvas, force layout in a worker) unless a dependency
    is chosen. A dependency is a download, so the founder is asked first.
- **Reader side panel: *Connected*.** It lists the open paper's strongest edges (type, the other
  paper, the one sentence, Go), and *Methods in this paper*: each method with its canonical name,
  its names elsewhere, and its sources.
- **Settings.**
  - *Knowledge packs* (§9.5).
  - *Read sources online for methods*: off by default; with a depth and a daily budget.
  - The model route for the kind of work *connections* (C3 Hybrid).

## 12. Tests and golden sets

- **Signatures:** unit tests per family and per reduction (§5), and a snapshot of the operator
  table.
- **Golden method pairs** (`fixtures/golden/connections/methods.toml`): equivalent names across
  fields, as each method's names with the expected relation.
  - PCA ≡ POD ≡ Karhunen–Loève ≡ EOF
  - Kriging ≡ Gaussian process regression
  - BEM ≈ method of moments (EM) ≈ panel method
  - Backpropagation ≡ reverse-mode AD ≈ adjoint method
  - Kalman filter ⊂ Bayesian filtering, and ≈ recursive least squares
  - Simulated annealing ⊃ Metropolis sampling step
  - FEM ⊂ Galerkin method (FEM is the Galerkin method with piecewise polynomial bases)
  - Finite volume ≈ control-volume method
  - EM algorithm ≈ Baum–Welch (HMM case)
  - Lattice Boltzmann ⊂ kinetic methods

  The scorer prints precision and recall of the relations, and whether every quote shown exists.
- **Golden paper pairs** (`fixtures/golden/connections/pairs.toml`): open-access fixtures with
  expected edge types, among them **BEM for Laplace ↔ steady heat conduction** (same equation;
  method applied to the problem of), a POD paper ↔ a PCA paper (same method, other names), and
  pairs that must **not** connect. Measured: precision@5 per paper, and the edge type accuracy.
- **Pack builder:** tests on recorded API pages (`fixtures/replay/wiki/`). Cutting, skipping,
  paragraph rules and the manifest are snapshot-tested. A pack's checksums are verified.
- **Ladder:** recorded responses for metadata, open text and arXiv source. Depth and budget limits
  hold. A DOI with a wrong title is dropped. Air-gap stops it.
- **Verifier:** Replay of the model. An explanation with a quote that does not exist is not shown.
- **e2e** (`e2e/connections.mjs`, with the model): two fixtures give the expected edge, and hover
  shows the sentence and both quotes, with Go landing on the page. The Connected panel lists the
  edge. Settings lists packs. Parts are added to `e2e/layout.mjs`.

## 13. Steps (Stage E)

Each step is done when its tests pass, the project map is updated, and it is committed. Steps
that download anything (packs, models, crates, live pages) are started only with the founder's yes.

| Step | What | Done when |
|---|---|---|
| **E0** | Golden sets: method pairs and paper pairs (§12); the scorer `cargo xtask connections-score` | the sets and the scorer run (no engine yet: all misses) |
| **E1** | Engine skeleton: contract, core, store adapter, facade, arch-check order, `CONTRACT.md` | `cargo xtask arch-check`, conformance tests |
| **E2** | Equation signatures (§5), for papers' formulas | unit tests per family and reduction |
| **E3** | Paper profile: units, paragraphs, embeddings by paragraph, equations, method mentions with their citation markers | engine tests on fixtures |
| **E4** | Method cards, section by section (§6) | Replay tests; the golden 30 sections |
| **E5** | Method registry and names (§7) | the golden method pairs from papers alone (recall measured) |
| **E6** | Knowledge packs: format, reader, `cargo xtask wiki-pack` (no cards; §9.7), **Core pack (~5,000 pages)** built, cards made when needed and kept, Settings → Knowledge packs, §4.1 download | pack tests; the Core pack measured (pages, paragraphs, size); golden method pairs with the pack |
| **E7** | Source ladder (§8): knowledge commands §8.4, shadow papers, depth and budget, always run with the pack | recorded-response tests; golden pairs with sources |
| **E8** | Channels and fusion (§10.1–10.3) | the golden paper pairs (precision@5 measured, BEM ↔ heat conduction found) |
| **E9** | Verification and hover explanation (§10.4) | Replay tests; quotes exist |
| **E10** | Interface: Connections view, the Connected panel, method card | `e2e/connections.mjs`, layout parts, Light and Dark screenshots |
| **E11** | Field packs toward ~30,000 pages (§9.3), and the personal pack (§9.4) | each pack measured and tested |
| **E12** (later) | Citation graph between papers ("connected papers" style): co-citation and bibliographic coupling, on top of E7's sources | its own design note |

**Order:** E0 → E1 → E2 → E3 → E4 → E5 → E6 → E7 → E8 → E9 → E10, then E11 and E12.

- E2 needs only Document and Understanding.
- E6 needs the embedding model decided (§14).
- The pack builder, format and reader (§9.8) were built ahead of E3–E5 on 2026-12-16, at the
  founder's request, so the Core download can start once it is allowed.
- E7 shares the arXiv source download with D3.

## 14. Decisions still open

1. **Embedding model.**
   - `multilingual-e5-small` (384 dims, already in B1) is weak on mathematical text.
   - Candidates are a larger general model (768 dims) and a scientific one.
   - It is measured on the golden pairs before the Core pack is built: are PCA/POD and BEM/MoM
     near each other?
   - This is a download, so the founder is asked first.
   - **First measurement, offline (2026-12-16), local `e5-small-v2` (384 dims).** On the 23
     fixture papers (text by `pdftotext`, first four pages) and the golden sets of §12:

     | Text compared | Related pairs | Must-not pairs | Other pairs | Separates related from must-not | Partner in a paper's top 3 |
     |---|---|---|---|---|---|
     | Abstract | 0.88 (min 0.84) | 0.76 (max 0.79) | 0.82 (max 0.89) | always (AUC 1.0); 0.92 against other pairs | 19 of 22 |
     | Mean of all paragraphs | 0.95 | 0.88 | 0.91 | AUC 0.98; 0.87 against other pairs | 13 of 22 |
     | Closest two paragraphs | 0.90 | 0.82 | 0.86 | AUC 1.0; 0.83 against other pairs | — |
     | Method names alone (§12 methods) | 0.85 | — | 0.81 | AUC 0.74 | — |

     What it shows:
     - **Same field, same method: dependable as a finder.** A paper's abstract finds its
       related fixture paper first or within the top 3 in 19 of 22 cases, and every must-not
       pair scores below every related pair.
     - **Scores are bunched** (0.76–0.98 for any two papers), so a fixed threshold such as 0.8
       means nothing. Nearness is used as a **rank within a paper's candidates** (or a score
       against that paper's own mean), never as an absolute number.
     - **Averaging a whole paper blurs it** (13 of 22): a paper is compared by its abstract, its
       method section and its closest paragraphs, not by one mean vector.
     - **Other names across fields: not by meaning.** By name alone PCA–POD scores 0.81 and
       kriging–Gaussian process regression 0.76, at or below the mean of unrelated method names
       (0.81). This is the case the engine exists for, so it rests on the other channels:
       signatures (§5), names and relation sentences (§7), the pack's definitions and the model's
       section-by-section verdict (§8). Meaning alone gives *same family* at most, as §7 says.
     - Limits: 11 related and 4 must-not pairs, mostly from machine learning and PDEs; "other
       pairs" are unlabelled and include some related ones.
     - **With the two cross-field pairs (papers added the same day, 27 fixtures).** By abstract,
       *BEM for Laplace ↔ steady heat conduction* ranks 2 and 5, but *POD of a wake ↔ PCA
       tutorial* ranks 22 (of 26) from the POD paper and 9 from the PCA one, and scores 0.79,
       below most unrelated pairs. Over all 13 pairs, 19 of 26 partners are in the top 3. Paper
       text alone does not join a method's names across fields, as the names check showed; the
       pack's definitions (below), signatures and relation sentences have to.
   - **Second measurement: definitions (2026-12-16, with the founder's yes).** The Wikipedia
     leads (plain text) of the 25 method names of `methods.toml` were downloaded (15 requests;
     kept in `target/wiki-pack/golden-methods/`, not in Git).
     - Three names have no page of their own (*panel method*, *control-volume method*, *kinetic
       methods*: the search gave *CFD*, *Volume of fluid*, *Kinetic energy*), so their pairs were
       left out. *Gaussian process regression* redirects to *Kriging*: Wikipedia itself joins
       that pair, which the names channel (§7, redirects) takes without any vector. *Method of
       moments* needed its exact title, *(electromagnetics)*: the plain title is the statistics
       method of the same name.
     - 12 pairs were tested among 22 pages (21 candidates for each name):

       | Text compared | Golden pairs | Other pairs | AUC | Partner first | Partner in top 3 |
       |---|---|---|---|---|---|
       | Name only | 0.84 | 0.81 | 0.75 | 9 of 24 | 11 of 24 |
       | First paragraph of the lead | 0.85 | 0.82 | 0.87 | 9 of 24 | 17 of 24 |
       | Whole lead (up to 1,500 characters) | 0.85 | 0.82 | **0.94** | 9 of 24 | **21 of 24** |

     - In 8 of the 12 pairs neither lead names the other, and the pair is still found: PCA ↔ POD
       ranks 3 and 4, POD ↔ EOF 1 and 2, Kalman ↔ RLS 2 and 2, FEM ↔ Galerkin 4 and 2. The
       nearness comes from what the methods do, not from shared names.
     - **So:** with definitions, e5-small is a good **finder** of other names across fields; it
       does not **decide** them (the partner is first in only 9 of 24, and the scores stay
       bunched). The pack's whole-section text is what is compared (§8 step 1), and the type of
       the relation comes from relation sentences, signatures and the model's verdict.
     - Not yet known: the same ranks among the ~5,000 Core pages rather than 21. This is E6's
       "golden method pairs with the pack" check, run once Core is built.
   - **Next.** One larger model (a download, asked first) on the same two checks; Core is built
     with e5-small unless the larger model is clearly better on them.
2. **The model that makes cards in the app.** The local Qwen3-4B is measured on 50 sections
   first; when it is weak, the *connections* route goes to the API in *Hybrid* (C3).
3. **Graph drawing.** The app's own code, or a library (a download; the founder is asked first).
4. **Exact Core scope.** The builder measures the category trees. The rules of §9.2 are tuned to
   reach about 5,000 pages with few non-method pages.
5. **Wikidata.** Its names and classes are useful, but in the 2026-12-16 check *Proper orthogonal
   decomposition* had no alias and no link to PCA, and no `P460` was set on the methods looked at.
   So Wikidata only helps, and never decides.

## 15. What the check of 2026-12-16 showed

- **Wikipedia summaries.** The REST summaries give a one-line description that is already
  field-neutral, for example *Boundary element method*: "Method of solving linear partial
  differential equations". *Kriging* states "also known as Gaussian process regression".
- **The text links methods that are the same.**
  - *Proper orthogonal decomposition* mentions principal components and Karhunen–Loève.
  - *Boundary element method* names the method of moments 5 times, and *Method of moments
    (electromagnetics)* names the boundary element method 8 times.
  - *Heat equation* states that a steady-state solution "is equivalently a solution of Laplace's
    equation".
- **Formulas.** They are in `<math>` LaTeX: 227 on *Heat equation*, 18 on *Method of moments*,
  4 on *POD*, and none on *Boundary element method*. So signatures come from pages where they can,
  and from sources otherwise.
- **Category sizes** (direct pages, without subcategories): *Numerical analysis* 244, *Partial
  differential equations* 221, *Optimization algorithms and methods* 177, *Numerical differential
  equations* 169, *Algorithms* 150, *Machine learning algorithms* 109, *Equations of physics* 74.
  Subcategories multiply these; the builder measures the trees.

## 16. Building E3–E10 (founder's go, 2026-12-16)

The founder asked for E3 to E10 in one go, with the Core download finished meanwhile. The rule
for this pass is **deterministic first, the model where it adds**:

- Every step gives a useful result without a language model. The equation, method-name,
  meaning, words and sources channels work offline, from the paper, the packs and the
  registry.
- Cards (E4) and the check and explanation (E9) use `inference.complete` when a chat model is
  there. Without one, an edge keeps its type and its evidence, and shows no sentence.
- Every model step is tested with recorded answers (Replay). Measuring it on the 30 golden
  sections needs the local model or the API route, and is a later run.

### 16.1 What each step reads, and from where

| Step | Reads (over the bus) | Pure core module |
|---|---|---|
| E3 profile | `workspace.get_paper`, `knowledge.index_paper`, `knowledge.passages`, `document.contents` and `document.equation` (LaTeX when the formula model is installed), `knowledge.references`, `document.citation_markers`, `inference.embed` (when an embedding model is there) | `profile` |
| E4 cards | `inference.complete`, one section at a time | `card` |
| E5 registry | the profiles, the packs (titles, redirects, aliases, relation sentences) | `registry` |
| E6 packs | the pack folder; `inference.embed` for the mention's context | `resolve` |
| E7 sources | `knowledge.resolve_reference` (network, only when allowed) | `ladder` |
| E8 edges | the profiles, the registry, the packs | `channels`, `fuse` |
| E9 explain | `inference.complete` | `explain` |
| E10 interface | `connections.*` | — |

### 16.2 The profile (E3)

- **Paragraphs.** The Knowledge passages, with their role (method, results, …), section and
  pages. Their vectors come from `inference.embed` (`passage`), in batches of 64, and are kept
  with the profile together with the embedder's name. Without an embedding model the profile
  has no vectors, and the meaning channel is off for that paper.
- **Equations.**
  1. Display equations from `document.contents`, with their LaTeX from `document.equation`
     when the formula model is installed.
  2. Otherwise, the lines of the text that read as an equation (an `=` with an operator sign
     such as `∂`, `∇`, `Δ` or `²` next to it). They are signed (§5), and only what signs is kept.
  3. **Named equations.** The text often names the equation: "Laplace's equation", "the heat
     equation", "Poisson's equation", "the Helmholtz equation", "Navier–Stokes". A name gives the
     family and its usual normal form, marked `named`, and is weaker evidence than a signed
     formula.
- **Method mentions.** A mention is a name the text uses for a method, with its sentence (word
  for word), page, paragraph and the citation entries at that sentence. Mentions are found by:
  - **known names:** the registry's names and the installed packs' titles and redirects,
    matched on word boundaries without case or plural differences;
  - **the shape of a method name:** a noun phrase ending in a method word (*method*,
    *algorithm*, *decomposition*, *analysis*, *filter*, *transform*, *regression*, *sampling*,
    *scheme*, *annealing*, *propagation*, …), with its abbreviation when one follows in
    brackets: "proper orthogonal decomposition (POD)";
  - **abbreviations:** once "X (AB)" is seen, later "AB" is the same mention.

  Mentions in method sections count more than those in the introduction or the related work.
- **Words and sources.** The paper's rare terms (for IDF across the library) and its reference
  keys (DOI, arXiv id, or the normalised title) for the sources channel.
- The profile is kept as one record per paper (`profile_data`, a new migration). It is made
  again when the profile version, the paper's file or the embedder changes.

### 16.3 Cards (E4)

- One call per section with the `method` role, plus the lead and the formulation and algorithm
  sections of the pack pages that a paper's method resolves to.
- The answer is JSON with the fields of §6. Every field has a quote, and the quote must occur
  word for word in that section (white space and hyphenation at line ends made one). A field
  whose quote fails is dropped.
- Reduce: a field keeps its first checked quote, and other values are kept as alternatives.
  No second model call in this pass: a disagreement is shown as two values.
- Kept by `(text hash, model, prompt version)`.

### 16.4 The registry (E5)

- **Names.** A name's key is its words in lower case, without "the", hyphens and dashes as
  spaces, the last word in the singular, and accents removed. The abbreviation in brackets is
  a second name.
- **Nodes from the packs.** Every pack page is a node: its title, redirects and aliases are its
  names. A relation sentence of a pack link gives a relation between the two nodes.
- **Names learnt from the text.** "X, also known as Y", "X (also called Y)", "Y, i.e. X",
  "X is equivalent to Y", "referred to as Y", "known in the Z literature as Y": the two
  names join, with the quote. A sentence that the page is "a special case of", "a
  generalisation of" or "a variant of" X gives that relation.
- **Joining.** A mention joins a node when its key is one of the node's names. Without a name
  match, meaning alone never joins a mention to a node. It may give *same family*, with the
  pack paragraph as evidence.
- `connections-score` reads the relations between golden names from the registry
  (`target/connections-methods.json`).

### 16.5 Packs in the engine (E6)

- **Resolving a mention:**
  1. a name match in the packs gives the page;
  2. otherwise, when the embedder is the pack's, the mention's paragraph is compared with the
     pack paragraphs. The nearest page is a candidate only. It is offered as *same family* and
     its paragraph is shown.
- **Install.** `connections.pack_install { folder }` copies a built pack into the packs folder
  and checks every hash. Download from a pinned address (§4.1) comes when there is a place to
  serve packs from. `pack_remove { id }` deletes it.

### 16.6 Sources (E7)

- `connections.trace { paper, mention }` follows the citations at the mention. Each one is
  resolved with `knowledge.resolve_reference` (metadata and abstract; network only when
  allowed).
- A source is kept only when one of the method's names is in its title or abstract, and its
  title is like the entry's (similarity ≥ 0.8 when the entry has a title).
- At most 3 sources per mention. Kept as shadow sources: work, why read, from which paper and
  mention.
- This pass reads abstracts only. Open text (arXiv source, open PDF) and depth 2 follow with
  the knowledge commands of §8.4.

### 16.7 Channels, fusion and types (E8)

- **Equation:** signatures from §5. An exact hash scores 1, a named reduction 0.8, the same
  family 0.6, and a named equation counts 0.8 of that, on each side.
- **Method:** shared nodes (or nodes the registry calls equivalent), weighted by how rare the
  node is in the library. A node named differently in the two papers gives *same method,
  other names*.
- **Meaning:** the abstract and the method paragraphs, as the highest cosine among them, used as
  a rank among the paper's candidates (§14.1), never as an absolute number.
- **Words:** shared rare terms, by IDF over the library.
- **Sources:** shared reference keys, and one paper citing the other.
- **Fusion.**
  - Each channel's score becomes a z-score against the paper's other candidates.
  - A pair is kept when it is in each paper's top *k* (10), or when the equation or method
    channel is strong on its own.
  - Its confidence grows with the number of independent channels that agree.
  - Meaning or words alone give at most *related*.
- **Type**, the strongest that holds:
  - *same equation*, *same method, other names*, *same method*, *special case*;
  - *method applied to the problem of*: one paper's method node, and the other's equation
    family, are the same as in the first paper's problem;
  - *same problem*, *shared source*, *related*.
- Edges are made again for the whole library when a profile is added or changes. The cost is a
  pass over the pairs that share an index key, plus the meaning top-k.

### 16.8 Explanation (E9)

- `connections.explain { id }` (or the first hover) sends the edge's evidence quotes, never
  the whole papers.
- The answer is `{ relation, sentence, quotes }`. Every quote must be one of those given, word
  for word. Otherwise the sentence is dropped.
- Kept by the evidence hash, the model and the prompt version.

### 16.9 Interface (E10)

- **Reader side panel *Connected*.** The open paper's edges (type, the other paper, the
  sentence or the evidence, *Go*). Under it, *Methods in this paper*: each method with its
  names elsewhere and its pack page. *Find connections* profiles the library.
- **Connections view** from the library: the papers as nodes in the app's own force layout (SVG,
  no new dependency), edges coloured by type, filters by type and confidence, and the hover
  card of §10.4.
- **Settings → Knowledge packs:** the installed packs (name, pages, size, version),
  *Install from folder…* and *Remove*.
- English only, Light and Dark, and the `e2e/layout.mjs` parts.

### 16.10 Measured at the end of this pass

- `connections-score` on the 27 fixtures, run through the command line (`ep`) with the real
  engines and e5-small, without and with the Core pack.
- Not measured in this pass: the 30 golden card sections (needs the model run), and live
  sources (needs the network for the fixtures' references, asked first).

Measured on 2026-12-17, without a pack (the Core download was still running). The 27 fixtures
were profiled in 6 minutes; 25 have vectors, while the two scanned ones have no text. That gave
333 method nodes and, in the end, 55 edges.

| Run | Edges | Type right (17 labelled pairs) | Mean P@5 | Wrongly connected |
|---|---|---|---|---|
| first rules | 108 | 9 / 17 (52.9 %) | 16.8 % | 0 / 4 |
| an equation counts by how central it is | 42 | 9 / 17 | 20.6 % | 0 / 4 |
| a method each paper calls its own joins them however common | 55 | 12 / 17 (70.6 %) | 26.1 % | 0 / 4 |

What changed between the runs, and why:
- Equations named in passing joined nearly everything. A benchmark paper lists many PDEs, and
  every elliptic equation reaches Laplace's through enough reductions, so 13 of 14 neighbours of
  a paper sat at the same 0.612. An equation now counts by its role, by how many times it is
  given (up to 3), and less in a paper that lists four or more families. Each reduction taken
  lowers the match (one 0.8, two 0.6, more 0.4). A sentence of the title block (affiliations,
  e-mail) gives no equation.
- PINN is in 9 of the 27 papers, so its IDF (0.33) kept two PINN papers apart. A method named in
  the paper's title, or 8 times and more, is its own: two papers that share their own method
  join at 0.75 × the relation, whatever the library holds.
- What still misses: POD ↔ PCA, which needs the pack's "also known as" relation (the golden
  pair waits for the Core pack). Two same-method and same-equation pairs of the operator-learning
  papers need the formulas of the other papers (no LaTeX reader of their display equations yet,
  E2 coverage). One same-problem pair has no shared method name.
- P@5 is low partly because the golden set labels only one or two pairs per paper. Edges
  between other PINN papers count as misses although they are true.
- The method golden set (16 relations) scores 0 without a pack. The fixtures alone state no
  "also known as" sentence between two method names, so the registry relates nothing.

With the Core pack (measured 2026-12-17). Stage A of the download read 21,774 titles, and
stage B fetched the text of the candidates. 4,003 pages were kept (2,880 by class, 1,123 by
formulas) out of the 5,000 planned, with 59,208 paragraphs and 108,069 formulas (3,265 signed).
The pack is 88.5 MB, with e5-small vectors (384 dimensions); embedding took 28 minutes.

| Run | Edges | Type right | Mean P@5 | Wrongly connected | Method relations right |
|---|---|---|---|---|---|
| no pack (last run above) | 55 | 12 / 17 | 26.1 % | 0 / 4 | 0 / 16 |
| Core pack | 120 | 14 / 17 | 16.8 % | 1 / 4 | 2 / 16 (P 100 %) |
| Core pack, a one-word topic counts half | 119 | 14 / 17 (82.4 %) | 19.9 % | 0 / 4 | 2 / 16 (P 100 %) |

- The pack finds POD ↔ PCA (`same_method_other_names`, 0.613) through its "also known as"
  sentences, and the operator-learning pair through shared pack nodes.
- The pack gives 659 method nodes instead of 333. A pack page named by one general word
  ("Combustion") joined a biomass paper to a propane flame paper. A one-word name with no
  abbreviation now counts half in the method channel.
- P@5 falls because many more true-looking same-method edges (the PINN group) crowd the top five,
  while the golden set labels only a pair or two per paper. The next step is a ranking that
  prefers rare nodes within the top five, measured against a fuller label set.
- Method relations: 2 of the 16 golden relations are found, both right. The other 14 need pack
  pages the Core selection left out, or a node that relates names by a sentence of a page outside
  the pack.

## 17. The library map (founder's request, 2026-12-17)

The founder asked for the map to belong to a folder, not to one paper. It should sit beside *Ask
the library* and be made for the folder shown, or for the papers selected. It is three
dimensional: papers close in meaning sit close together. Connections are coloured by their kind,
and hovering or clicking one opens a box with the model's explanation of why the two connect.
Coloured clouds show the areas of science of the papers. The methods and equations the papers
share (Laplace's equation, one method under its names in several fields) show on the map,
linked to the papers that use them.

### 17.1 Where

- **Map** is a new item in the library's left column, under *Ask the library*. It draws the
  papers the list shows: the folder, the tag or the whole library. With papers selected, it
  draws only those. The selection bar gets a **Map** button too.
- The side panel's *Map* button goes. The Connected panel stays about the open paper.

### 17.2 What the engine gives (`connections.map`)

`MapQuery { papers? }` → `LibraryMap { papers, edges, fields, methods }`. Nothing is asked of a
model, and nothing is downloaded.

- **Places (3D).** A paper's meaning vector is the mean of its abstract, method and introduction
  paragraph vectors (all its paragraphs when none have those roles). Two papers are far apart by
  the cosine distance of their meaning vectors. Classical multidimensional scaling (double-centred
  distances, top three eigenvectors by power iteration) gives the first places. 200 steps of a
  force layout then pull connected papers together (by edge confidence), push all papers apart a
  little so none overlap, and keep each paper near its MDS place. The result is scaled into a
  unit ball. It is deterministic: the same papers give the same map. A paper without vectors
  starts at the mean of the papers it connects to, or on the outer shell.
- **Fields (the clouds).** Papers are grouped by average-link clustering on the same distance.
  Groups are merged while their mean distance stays under the median pair distance; a group
  needs two papers, and a single paper joins no cloud. A group is named by what most of its
  papers share, most specific first: a method node used by more than half of its papers and by
  few outside it; else the equation family it shares; else its two strongest shared terms. A
  cloud's centre and radius come from its papers' places.
- **Methods and equations on the map.** A method node used by at least two papers of the map,
  with all its names (`MethodNode.names`), shows as its own small mark. So does an equation
  family that at least two papers give centrally (§16.7, `central` ≥ 0.5; `unknown` never). Each
  links to its papers. At most 16 show, the rarest outside the map first. A mark sits at the mean
  of its papers, pushed a little off it.
- **Edges** are the stored edges with both papers on the map.

### 17.3 How it looks and works

- It is drawn on a canvas by the app's own code, with perspective and depth: farther things are
  smaller and fainter. It needs no new library. Drag to turn it, scroll to come closer, and it
  turns slowly by itself until touched. *Reset view* is a button.
- Papers are spheres; their size grows with their number of connections. Method and equation
  marks are smaller diamonds. A field is a soft coloured cloud behind its papers, with its name.
- Edge colours by kind: equation kinds blue, method kinds green, method under other names teal,
  special case violet, method applied to a problem amber, shared source and data grey, related
  dashed grey. A legend names them; a click on a legend entry hides or shows that kind.
- Hover shows the title or the names. A click on a paper opens a box with its title and its
  connections in this map, with a button to open it. A click on an edge opens a box with the kind,
  the strength and the quotes on both sides, and asks for the explanation (`connections.explain`,
  kept once made). Without a model, the box says so and the quotes stay. A click on a method or
  equation mark lists its names and the sentence in each paper that names it.
- The map is read by a screen reader as a list: each paper with its connections, in the same
  order as the drawing. The keyboard moves through the papers (arrows) and opens the box
  (Enter).
- Light and dark themes use the theme's colours; a cloud's colour is a fixed hue at low
  opacity, the same in both themes.

### 17.4 Proof

- Core: the same papers give the same places; papers of one topic sit nearer each other than
  papers of two topics; every place is inside the unit ball; a field needs two papers and is
  named by its shared method; methods and equations show only when two papers share them.
- Facade: `connections.map` over the bus with fake engines gives only the papers asked, and only
  the edges between them.
- End to end: the map opens from the library for a folder and for a selection. A click on an
  edge shows its box with quotes. Shots in Light and Dark, and every layout case.

### 17.5 After first use (founder report, 2026-12-17)

What the founder saw: on a library of 22 papers the map was a knot. Labels covered each other,
topics were named by generic words ("training", "Comparative analysis"), one far paper shrank
the rest into the middle, and the map turned in 3D so nothing stayed where it was. Map from Home
said "0 papers". The goal is a map a researcher reads at a glance: which topics the library
holds, which papers belong to each, what joins them, and why two papers connect.

**Engine (core, pure).**

1. **Placed by what papers are about.** Each paper's topic words are its title (three times)
   and its opening (abstract, else introduction, else first paragraphs; at most 3 paragraphs and
   2500 characters): words and pairs of words, weighed by TF-IDF over the terms two papers or
   more share. Two papers' distance is 1 − the cosine of these words; a paper with no words
   falls back to its meaning vector. A paper whose words no other paper shares stands apart.
2. **Topics are cut where they stand most apart.** Average-link groups (Lance–Williams), cut at
   the best mean silhouette among cuts of at most 40 groups (on a tie the finer cut); with no
   cut above 0.02 the papers form no topics. A topic needs two papers.
3. **Named by what its papers present.** In order: a method most of its papers present in their
   titles or openings (`named_by: method`); an equation two or more give (`equation`); a phrase
   of its titles (`title`); a method its papers use; a pair of words of its openings (`terms`).
   Phrases are scored by the share inside less the share outside, a phrase of two words 1.3
   times a word and of three 1.5 times. Generic words (method, model, training, analysis, …)
   never name a topic or a mark. Names in capitals are written as read ("Foundation Model").
4. **Marks** (shared methods and equations) join names a PDF ran together
   ("PhysicsInformed"), drop generic names, and rank those that join topics first.
5. **Scaled so the 90th percentile of distances from the centre is 0.75**, places clamped at 0.9:
   one far paper no longer shrinks the rest.
6. **A flat layout** (`MapPaper.flat`, `DiscoveredWork.flat`): stress majorisation (SMACOF, 200
   steps, started from classical scaling) towards the distances, papers of one topic a quarter
   nearer and of two topics a sixth farther, then papers on top of each other pushed apart.

**Interface.**

1. **Flat by default**, fitted to the window, dragged to move, zoomed at the pointer (wheel,
   double click, buttons, + − 0); **3D** one click away (it turns until touched). The choice is
   kept.
2. **Topics are soft shapes** around their papers, coloured, with their name above, never
   covered. Papers are coloured by topic.
3. **Names never cover each other**: topic names first, then the papers most wanted (chosen,
   pointed at, found, most connected); a name with no room is tried shorter, else left out.
4. **Strongest links only** by default (each paper's best link and every link of 0.75 or more);
   all links one click away; a paper pointed at shows all its own.
5. **A pane beside the map**: with nothing chosen, the topics with their papers, the papers in
   no topic, and the methods and equations papers share. A paper chosen: its topic, its
   connections with the model's sentence, the methods it shares. A link chosen: why the two
   connect (the model's sentence, with "paper A/B" written as the papers' names) and the quotes
   with their pages. A topic chosen: what names it, its papers, what they share, its strongest
   links inside and its links to other topics.
6. **Find a paper** in the header lights the papers whose titles match.
7. **Map from Home** maps the whole library.

**Proof.** Core: papers are grouped by what their titles and openings say; a topic is named by
what its papers present, never by a generic method; a method written two ways is one mark; a
far paper does not shrink the others into a knot; the flat layout keeps each topic together and
apart from the others where a side view of the 3D places does not. Reader: the fit, zoom at the
pointer, strongest links, shapes, names placed without covering, names put for "paper A/B"
(`tests/connections-view2d.test.mjs`). End to end: choosing a paper lists its connections in the
pane; choosing a connection explains it; the overview names the topics.

## 18. Discover from one paper (founder's request, 2026-12-17)

On the page of one paper, its map has a **Discover** button. It walks outward from the paper:
the works it cites, and the works that cite it. Then, as many levels as the person chooses, it
walks the references and citations of those works too, like Connected Papers. Each work's
abstract is read from the open scholarly sources by DOI, and embedded. The works are drawn in
3D with the same view as the library map (§17.3): close in meaning and in the citation graph is
close in space.

### 18.1 What the person chooses

- **Levels:** 1, 2 or 3. Level 1 is the paper's own references and citations.
- **Per work:** how many references and how many citing works are taken from each work, 5, 10 or
  20, most cited first. At most 200 works in all; when the walk would go past that, the most
  cited are kept.
- Discover runs only when the network is allowed in Settings → Sources. The person presses the
  button: nothing is asked by itself. Every request goes through the Knowledge engine (its
  network log, its cache, its pacing).

### 18.2 What is read

- **The paper as a work:** found by its DOI, else by its exact title (`knowledge.scholar_search`).
- **References** come from a new Knowledge command, `knowledge.work_references { work, limit }`
  (OpenAlex `cited_by:`, else Semantic Scholar references). **Citing works** come from
  `knowledge.citing`.
- **Meaning:** "title. abstract" of each work is embedded with the library's embedding model,
  cut to 900 characters. The paper itself uses its own profile vectors when it has been profiled.
  A work with no abstract is embedded by its title alone.
- **Already in the library:** a work whose DOI or arXiv id or exact title matches a paper of the
  library is marked, and opens that paper.

### 18.3 Where the works sit (core, pure)

- Similarity of two works = 0.6 × the cosine of their vectors + 0.4 × how many neighbours they
  share in the citation graph walked (Jaccard of their cited and citing works, within the walk).
  That is bibliographic coupling and co-citation, as Connected Papers uses them. Distance is
  1 − similarity.
- The places come from the same MDS and force layout as the library map (§17.2), with links
  pulling cited pairs together. They are deterministic.
- Clusters are average-link groups, as in §17.2. Each is named by the two strongest words its
  works' titles share (stop words out, by how rare they are in the walk).

### 18.4 What is kept

The walk is kept as a memo (kind `discovery`, by paper, levels and count per work), so opening
it again asks nothing. *Discover again* walks anew. Asked again with the same choices, it reads
the kept walk.

### 18.5 How it looks

- The view is the same 3D view as the library map. The paper is the big centre sphere. Works it
  cites are blue, works citing it are orange, and works further out fade with their level. A
  sphere's size is its citation count (log scale). A work in the library has a ring. Clouds are
  the clusters, with their names.
- Links: cites, as thin arrows from the citing work to the cited one.
- Hover names the work. A click opens a box with the title, authors, year, venue, citation count,
  abstract and how it is linked to the paper (cites it / cited by it / level 2 through …). The
  box has buttons: open the paper if it is in the library, add its free copy if it has one
  (`knowledge.fetch_fulltext`, the person's action), and open its page in the browser.
- While walking, the view shows how far it is (works read, level), and the walk can be stopped.

### 18.6 Proof

- Knowledge: the references of a work are read from recorded replies.
- Core: shared neighbours pull two works together; the same walk gives the same places; clusters
  are named by their titles' words.
- Facade, with fake engines: the walk goes as many levels as asked and no further. The count per
  work is kept. The network off is an error before anything is asked. A kept walk asks nothing
  again. A work in the library is marked.
- End to end, with recorded scholarly replies: Discover from a paper shows the works and opens a
  work's box.

### 18.7 After first use (founder report, 2026-12-17)

What the founder saw: a paper with a full bibliography but no DOI could not be discovered at
all ("the paper has no DOI and no source knows its title"). A walk of 200 works drawn as who
cites whom, every title written, was unreadable. The goal is the works *meaningfully* near the
paper, as Connected Papers shows them, not the citation lists.

1. **The paper's own references come first.** Level 1's references are the paper's bibliography
   (`knowledge.references`), each entry resolved by `knowledge.resolve_reference` with the
   network (DOI, abstract), at most 60 entries. When the paper is known to a source (its DOI,
   else its exact title found), the source's reference list adds what the bibliography lacks,
   and the works citing it are read. A paper with neither DOI nor a found title is walked from
   its bibliography alone. Only a paper with no bibliography and no source entry is an error.
2. **Keep the meaningful works.** The walk is the pool (up to 200 works). Each work's
   similarity to the paper is 0.6 × the cosine of meaning + 0.4 × shared neighbours (§18.3).
   The 60 most similar are kept with the paper; the rest are dropped.
3. **Links are meaning, not citations.** Each kept work is linked to its 3 most similar kept
   works when their similarity is 0.35 or more (`near: [NearLink { a, b, similarity }]`). The
   layout pulls by these links. Who cites whom stays in `links`, for the box ("cites this
   paper"), and is not drawn.
4. **Colour is the kind of work**, found from the title and abstract: `simulation`
   (numerical, computational), `experimental` (laboratory, measurements, wind tunnel),
   `theoretical` (analytical, proofs, models on paper), `review` (survey, overview),
   `field` (observational, field data, inventories), `data` (datasets, software, tools),
   `other`. Words of each kind are counted; with an embedding model, the work's vector is also
   compared with a sentence describing each kind, and the two are added. The legend lists the
   kinds present and hides or shows each.
5. **Size is citations, as in Connected Papers:** the radius grows with the log of the citation
   count, relative to the most cited kept work. The paper itself has a ring.
6. **Names only on hover** (and for the work whose box is open). Group names stay, small.
7. **It stays.** The walk is kept (memo kind `discovery-2`; walks of the first version are
   walked again once). The library map stays open across going to a paper and back, and the last
   map shown is opened again after a restart.

### 18.8 Flat, named and listed (founder report, 2026-12-17)

What the founder saw: the walk drawn in 3D, turning, every work a small dot without a name; one
group held almost every work and another was called "Works". A researcher could not tell what the
paper builds on or what to read next.

1. **Groups as on the library map** (§17.5): cut where they stand most apart; a group holding more
   than half the works (8 or more) is cut again on its own, weighing only cuts with two groups of
   three or more, so a few odd entries of a bibliography do not leave every other work in one
   group.
2. **Named by the phrase most of its works share** in their titles and abstracts (first 600
   characters) and few other works do, a name not given to another group; else the two words its
   titles share most; else none, and the reader names it "Around “…”" after its most cited work.
3. **Flat by default** (`DiscoveredWork.flat`), like the map: fitted, dragged, zoomed; groups as
   grey shapes with their names (colour is kept for the kind of work alone); 3D one click away,
   where names that would cover others are left out. Changing the levels or works per work says
   that the map shown is of the earlier choice until Discover is pressed.
4. **Every work has a short name** where there is room: "Surname et al. Year" when the sources
   know them, else its title cut short; the paper's own title is always written.
5. **A pane beside it**: with nothing chosen, what the walk found (works it cites, works citing it,
   works in the library), the works already in the library, the groups with their most cited works,
   and the works in no group. A work chosen: its kind, how alike it is, how it was reached, its
   group, its citations, open, add its free copy or open its page, its abstract and the works
   closest to it in meaning. A group chosen: its works, the most cited first.
6. **Find a work** by title, author or year.
7. **A walk kept before** is brought up to date when read: flat places from its places in the
   ball, its groups named anew.
8. **Names read right from the reference list**, since a work the sources do not know is named
   from its entry: accents printed apart from their letter ("Sirok´ y") are put back, a hyphen at a
   line end stays before the second half of a compound ("physics-" then "informed" reads
   "physics-informed"), the year is never read from an arXiv number or DOI, a team can be an
   author ("The PyTorch Lightning team"), name particles ("van den", "da") stay in the name, a title cut at its own commas ("Mastering
   Atari, Go, chess …") is joined again, and an entry whose title comes before "(2018)" is read
   by commas (document `INTEL_IMPL` intel-8).

**Proof.** Core: a group is named by a phrase its works share in titles or abstracts, never
"Works"; a few odd works do not leave all others in one group; a walk kept before flat places
gets them, its groups apart. Reader: the short name of a work. End to end: Discover opens and asks
nothing; it says when sources are off.

### 18.9 What links them, more from here, filters and rank (founder request, 2026-12-18)

What the founder asked: show what topic each pair of works is linked over, as an action of its
own; walk further from one chosen work ("from here, 2 levels, 10 per work") and add what is found;
filter by method, kind of paper and the like; and size works by rank, not by count, since a work
cited 30 000 times and one cited 100 times both matter, ranked among its neighbours and not across
the whole walk.

1. **Phrases of each work** (`DiscoveredWork.phrases`, at most 6): the phrases of its title and
   abstract that at least two works of the walk use and at most three in five do, scored by
   length and rarity; phrases that say nothing ("based", "approach", "via" at either end), short
   single words and phrases another holds are left out, and phrases that run into each other are
   told as one ("model predictive" and "predictive control" as "model predictive control").
2. **What links them** (`connections.discover_links`, asks no source): for every citation and every
   link of meaning, the phrase both works use and few others do; else the two long words both use
   ("Buildings · control"); else none. The topics are counted, words in the singular and case
   apart told as one. In the reader it is a button of its own ("What links them"): the overview
   lists the topics with their counts; a topic chosen lights its links; a work chosen draws its
   links in the accent colour with the topic named on each, and lists them in the pane.
3. **Discover more from here** (`connections.discover_more`): a work chosen, its levels (1–3) and
   works per work (5–20) are walked as a walk from the paper is, and every work found is added to
   the kept walk (none taken away); its level counts on from the work's own, `via` names the work
   it was reached from, and the work walked from is marked `expanded` (a dashed ring). The walk
   with its additions is kept under the paper's own choice, so it opens again as it was left.
4. **Filters** (reader only): method or topic (the phrases at least two works use, by count),
   years, cited at least 10 / 100 / 1000, reached as reference or citing, only works in the
   library; the kinds in the legend stay as they were. Works left out are not drawn; "n of m works
   shown" says how many are.
5. **Size by rank among neighbours**: a work's size is where its citation count stands among the
   works it is linked to (citations and meaning), not its count against the whole walk: below plus
   half of those level, over those with a known count. A work with no known count is drawn
   smallest; with no neighbour known, in the middle; the paper is never smaller than a middling
   work. The pane says it: "Cited n times · more than a of its b neighbours with a known count".

**Proof.** Core: each work is told by the phrases it shares with a few others; a link is about the
phrase both use and few others do; phrases that run into each other are told as one; a link with
no phrase in common is told by two words both use. Facade: more is walked from one work and added,
every old work kept, levels counted on, `via` set, out-of-range choices refused; every link says
what it is about and the topic counts add up. Reader: standing among neighbours, filters, phrase
choices.

## 19. What a link stands on (founder request, 2026-12-18)

A link said its kind and little else: on the map one line ("Same method · Strong"), in Discover a
phrase that could be a journal's name ("AIAA Journal"). The founder asked that every link say what
kind of connection it is and what it rests on — above all links of content: the shared key
concepts, methods, equations, references or problem — that one equation under two fields' names
links their papers (the Laplacian in electrostatics and in heat conduction), that one method under
two names does (the names differ, the procedure is one), and that journals are never what links
two works: journals are a view of their own, off until asked for.

### 19.1 What a link carries (`Edge.shared`)

Every edge carries a list of what its two papers share, made with the edge from the same channels
(no model): the equation they meet in (its usual name, each paper's own name of it, and the
special cases taken until the two forms are one: "steady state", "no source"); up to six methods
both use (each paper's own name where they differ; for two related methods how the first stands to
the second); what both cite (one cites the other, the number of references in common); up to four
terms of both texts; and their closest sections. Terms are phrases of two words or more that both
papers use at least twice and few other papers of the library do; a piece of a method either paper
names ("eddy simulation") and the phrases every paper writes ("numerical simulation", "loss
function") are not told. Two forms that meet only after two special cases are told only when both
papers dwell on them. The equation decides the kind when it clearly beats the method.

### 19.2 Named equations

The table of named equations knows the names fields give one form: Darcy flow and the pressure
equation with Poisson's; screened Poisson and Debye–Hückel; Fick's second law, groundwater flow
and the heat equation; the acoustic wave equation with the wave equation; the Gross–Pitaevskii and
nonlinear Schrödinger equations; advection– and convection–diffusion. The longest name wins where
names overlap ("Navier–Stokes equations" is not also "Stokes equations"), a possessive is not a
word of the text ("Fick's" reads as "fick"), and names that only look alike ("reaction–diffusion
equation") name nothing.

### 19.3 Names known without a pack

With no knowledge pack installed the registry knew only what the papers themselves say. It now
starts from a small built-in table (`core/src/seed.rs`): about forty methods under the names
different fields give them (proper orthogonal decomposition = principal component analysis =
Karhunen–Loève = empirical orthogonal functions; Gaussian process regression = kriging; Tikhonov =
ridge; automatic = algorithmic differentiation; model predictive = receding horizon control), about
thirty stated relations (the finite element method is a special case of the Galerkin method; the
Smagorinsky model of the eddy-viscosity model; Fick's, Darcy's and Ohm's laws are of the family of
Fourier's), and common single-name methods so that papers meet on them. A pack still wins: two
pack pages are never joined, only related, and evidence of a built-in relation says "Known
relation", not "Knowledge pack".

### 19.4 Remaking the links

Edges are kept. They are made again, once, when the way they are made has changed (a version
number kept beside them), the first time the graph, the related list or the map is read.

### 19.5 Discover: concepts, and journals as a view

A link of a walk is told by, in order: a method both works name (or two names of one method, or
two related methods); an equation both name; else the phrase both use and few others do. The topics
are listed with their kind, methods and equations first. A journal's name is never a topic, a
phrase of a work or a group's name: phrases that hold a venue word or are held in any work's venue
are left out. Pointing at a drawn link shows a card: citation or closeness of meaning, the two
works, and what the link is about.

Journals are a view of their own, off by default. Turned on, the ten journals with the most works
are listed with their counts and the groups they sit in, each work wears a band in its journal's
colour, and choosing a journal lights its works.

### 19.6 How it looks

Library map: pointing at a link shows a card with its kind and strength, the two papers, and up to
five lines of what they share, each with a tag (Method, One method two names, Related methods,
Equation, Sources, Shared terms, Closest sections). The link's pane has the full list under "What
they share", above the model's sentence and the quotes; a paper's links name their first shared
method or equation; the Connected panel of a paper shows the same list under each link.

**Proof.** Core: one method under two names links two papers with no pack and each paper's name is
told; one equation under two fields' names is told with the step between the forms; shared terms
are phrases, never single words or plain talk; built-in names join one method, relate its special
cases and never join two pack pages; the longest equation name wins; a journal's name is never
what links two works; a shared method or equation is told before a phrase. Facade: the Laplace
link of the fixture library says its equation.
