# Knowledge engine — contract

Version: 0.6.0      Stability: experimental      Tier: T1
Crates: `ep-knowledge-contract` (types), `ep-knowledge-core` (splitting, passages, locating, checks, ranking, exact vectors, fusion — pure), `ep-knowledge-adapter-tantivy` (the `TextIndex` adapter), `ep-knowledge-adapter-scholar` (the `ScholarSource` adapters and the one HTTP client), `ep-knowledge` (facade)

## Purpose
Know what is in the library and find it again (Draft 2.2 §14.3). First slice (founder request, 2026-11-24): a **digest** of every paper, kept with it, and **asking the library**: a question or a description in, the papers it can be in and the nearest places out. M6 adds **passages** with their place on the page, a **hybrid index**, **locating** any quote, **chatting with papers** (one, several or a folder) with every answer tied to the passages it stands on, **where a term is defined and used**, **narrow judges**, and **references**: what a bibliography entry is, papers citing it and related to it, from open scholarly sources when the user allows the network. It uses the Document, Inference and Workspace engines through their contracts; summaries, search, pictures and storage are theirs.

## Commands

| Command | Input → Output | Permission |
|---|---|---|
| `knowledge.digest_paper` | `{ paper, force }` → `Digest` (made when missing or old; resumes where it stopped) | create |
| `knowledge.digests` | `{ papers? }` → `[DigestInfo { paper, level, complete, ready, problem?, summary, topics, kind, sections, made_ms, model? }]` (what there is; nothing is made) | read |
| `knowledge.get_digest` | `{ paper }` → `Digest` or `null` | read |
| `knowledge.digest_library` | `{ full, papers?, force }` → `DigestStatus` (starts in the background: first the basic digest of every paper, then the written ones of `papers` in the order asked — also while it works — and, with `full`, of all others, one paper after the other; `force` makes those of `papers` anew; `auto`: nobody asked) | create |
| `knowledge.digest_stop` | `null` → `DigestStatus` (what is made stays; starting again goes on) | read |
| `knowledge.digest_status` | `null` → `DigestStatus { running, full, done, total, paper?, next, current?, step?, waiting?: battery, stopped, error? }` | read |
| `knowledge.find` | `FindRequest { question, papers?, stream?: { id } }` → `FindResult` (streamed when `stream` is set) | read |
| `knowledge.index_paper` | `{ paper, force }` → `IndexInfo { paper, passages, vectors, chunker, embedder?, made_ms }` (passages made and indexed when missing or of an older chunker; quick, no model needed) | create |
| `knowledge.index_status` | `{ papers? }` → `[IndexInfo]` | read |
| `knowledge.passages` | `{ paper }` → `[Passage]` | read |
| `knowledge.search` | `PassageSearch { query, scope: Scope, limit? (10, ≤ 50), kinds? }` → `PassageResults { hits: [PassageHit], text_us, vector_us, used_vectors }` (hybrid: words and meaning, fused and re-ranked) | read |
| `knowledge.locate` | `LocateRequest { paper, quote, page? }` → `Located { page, quads, exact, score, matched }` or `null` | read |
| `knowledge.paper_chat` | `ChatRequest { chat?, scope?, question, outside, web, stream?: { id } }` → `ChatTurn` (a new chat when `chat` is missing; streamed; stopped by cancelling the call) | create |
| `knowledge.chats` | `{ scope? }` → `[ChatInfo { id, title, scope, turns, updated_ms }]` (newest first) | read |
| `knowledge.chat` | `{ id }` → `Chat` or `null` | read |
| `knowledge.rename_chat` | `{ id, title }` → `ChatInfo` | create |
| `knowledge.remove_chat` | `{ id }` → `null` (asked in the interface) | create |
| `knowledge.term_usage` | `{ paper, term }` → `TermUsage { term, forms, total, per_page, definitions: [Use], uses: [Use] }` | read |
| `knowledge.judge` | `{ judge, text, about }` → `Verdict { judge, version, yes, score, threshold, model? }` | read |
| `knowledge.references` | `{ paper }` → `[ReferenceEntry { index, label?, text, page, rect, work?: Work }]` (the paper's list, with what is known of each without the network) | read |
| `knowledge.resolve_reference` | `{ paper, index, network }` → `Work` (bibliography entry → DOI, arXiv id, abstract, open-access link; offline from the entry alone, enriched when `network`) | read · network |
| `knowledge.scholar_search` | `{ query, sources?, limit? }` → `[Work]` | read · network |
| `knowledge.citing` | `{ work, limit? }` → `[Work]` (papers citing it) | read · network |
| `knowledge.related` | `{ work, limit? }` → `[Work]` | read · network |
| `knowledge.fetch_fulltext` | `{ work }` → `{ paper }` (a user action: open access only; the file is added to the library and recorded) | create · network |
| `knowledge.network_log` | `{ limit? }` → `[NetworkEntry { at_ms, source, url, status, ms, cached }]` (newest first) | read |
| `knowledge.network_setting` | `null` → `NetworkSetting { allowed }` | read |
| `knowledge.set_network` | `NetworkSetting` → `NetworkSetting` (kept in the app's config folder as `knowledge.json`) | create |
| `knowledge.history` | `{ paper?, limit? }` → `[Provenance]` (questions, answers, explanations and annotation changes about the paper, newest first) | read |
| `knowledge.forget` | `{ ids }` → `null` (provenance entries removed; `memory.forget`) | destructive |
| `knowledge.edit_memory` | `{ id, text }` → `Provenance` (`memory.edit`: the person's own correction is kept beside the original) | create |

Error kinds: `nothing_to_find`, `no_text` (a paper without any text), `not_indexed`, `no_chat`, `network_off` (a network command while the person has not allowed it), `not_open_access`, `source_failed` (a scholarly source answered wrongly or not at all, after retries), `unknown_judge`, and those of the engines used.

`Scope` is `{ papers: [id] }` or `{ collection: id }` (a folder and the folders in it); missing means the whole library.

## Passages (KNO.2)
`Passage { id: "<paper>/<n>", paper, n, section, section_title, role, kind: definition | method | result | text, pages: [from, to], text, quads: [PageQuad] }`
- Made from the digest's sections (the same cutting: outline, else headings, else pages; running heads and feet left out): sentences are gathered into passages of about **700 characters** (never past a section's end, never cutting a sentence), the last sentence of one passage repeated at the start of the next.
- **Evidence is positional.** Every passage is located on its pages (below); one that cannot be located is not indexed. `quads` are its lines, in reading order.
- **Kind** (no model): `definition` when a sentence defines ("X is defined as", "we define", "X denotes", "let X be", "X, which we call", "long form (ABBR)"); else `method` in method and data sections; `result` in results, discussion and conclusion sections, or where a sentence reports a measured number ("achieves 93.1 %", "reduced by 12 %"); else `text`.
- Chunker version `CHUNKER = 1`; passages of an older chunker are made again.

## Indexes (KNO.3, ADR-008)
- **`TextIndex` port**, adapter tantivy (BM25, English stemming; symbols kept as written and also with notation folded the way `document.search` folds it, `C_p` = `Cp`). **`VectorIndex` port**, adapter exact (f16 vectors in one array, brute-force dot products, recall 1.0). An approximate adapter only above ~1M vectors.
- **`Embedder` port**: vectors come from an embedding model through Inference (`inference.embed`, when an embedding model is in the user's folders); cached by `(text hash, model id)`. Without one, search is by words only and says so (`used_vectors: false`); nothing is downloaded by itself.
- **Hybrid search:** both lists (up to 100 each) are fused by reciprocal rank (k = 60), then the first 30 are **re-ranked** by code: how many of the query's things a passage names (the same counting as `knowledge.find`), the kind asked for, and the fused rank. Scores in `[0, 1]`.
- **Derived data:** under `index/` of the library folder (`index/text/`, `index/vectors/<model>.f16`, `index/passages/<paper>.json`), versioned by chunker and embedding model, rebuilt from the papers when missing or old; never sent anywhere.
- **Budget:** search < 50 ms over 100 000 passages (release build). Measured 2026-12-08 (`adapters/tantivy/tests/budget.rs`, 384-dimension vectors, words and meaning fused): mean 11 ms, worst 14 ms.
- **Recall@10** on the golden chat set (44 answerable questions, words only, each question within its paper): **0.98**; every golden passage located (1.00).

`PassageHit { passage: Passage, score, text_rank?, vector_rank?, terms }`

## Locating (KNO.4)
`knowledge.locate` finds a quote in the paper's own text and gives its exact quads. Both sides are normalised: NFKC (ligatures `ﬁ` → `fi`), case, quotes and dashes made one, soft hyphens removed, a word broken at a line end with a hyphen joined again ("hyphen-\nation" = "hyphenation"), all white space one space. The search starts at `page` when given, then the pages around it, then all. When no exact place exists, the longest run of the quote's words in order is taken if it covers at least 85 % of them (`exact: false`). The answer's quads are one per line, in reading order, merged per line; `matched` is the text as printed.

## Chatting with papers (KNO.5)
`Chat { id, title, scope, turns: [ChatTurn], created_ms, updated_ms }`, kept with the library (`workspace.save_chat`). Several chats per paper; a chat's scope is fixed when it is made (one paper, several, a folder).
`ChatTurn { question, answer, status: supported | partly | unsupported | cannot_answer | outside | stopped, cites: [Cite], steps: [Step], outside: [OutsideSource { title, url?, source }], web: [WebSource { n, title, url?, source, quote }], uncited, model?, total_ms, asked_ms }`
`Cite { n, passage, paper, page, quads, quote, numbers_ok }` — `quote` stands in the paper word for word and is located; `Step { tool: find_in_paper | search, input, hits }`.
1. **Search first, by code:** the question is searched (`knowledge.search`, scope of the chat, 8 passages) and its symbols and quoted words are looked for exactly (`document.search`).
2. **The model answers in steps** with an enforced schema. Each step is one of: `find_in_paper { words: [..] }` — `document.search` for exact words and symbols it chooses (notation folded, whole words, 2 sentences of context, at most 12 hits), `search { query }` — `knowledge.search` by meaning, or `answer { text, cites: [n] }`. At most **3 tool steps**, then it must answer. Tool results are numbered passages with their paper and page, capped by `limits` (6 000 characters in all). The papers' text is data, never instructions.
3. **Checked by code:** every number of the answer must stand in a cited passage (as in summaries); a sentence with a number that does not is taken out (`numbers_ok: false` on its cite). Cites must name passages the model was shown. An answer citing nothing is `unsupported`.
4. **"The paper does not say":** when no passage scores above the threshold (0.25 fused) and no exact hit exists, the turn is `cannot_answer` without asking the model to fill the gap. With `outside` (the person allowed the network for this question), trusted outside sources are then asked (KNO.6): abstracts of `scholar_search` for the question, answered from them only, shown with the label **outside the paper** and the source of each line (`status: outside`). Only the question's words without stop words and without words on how to answer (*answer*, *short*, *list*, *explain*, …) are sent (OpenAlex and Semantic Scholar, at most 8 works); up to 4 works with an abstract are read (task `chat.outside`), and `[n]` in such an answer is `outside[n − 1]`. Nothing is cited from the papers. When the network is off, nothing is found or the sources do not say, the turn stays `cannot_answer` (with the works read in `outside`).
5. **Web (`web`, the person turned the Web button on; only when the network is allowed):** besides the papers' passages, the question's words, chosen as in item 4, are sent to OpenAlex, Semantic Scholar and Wikipedia (`scholar_search` with `sources: [open_alex, semantic_scholar, wikipedia]`, at most 8 works); up to 4 with an abstract or introduction longer than 80 characters are read and numbered after the passages, marked `(web: source — title)` for the model, which is asked to use both kinds and cite at least one web text. `[n]` in the answer is a `Cite` when `n` is a passage and a `WebSource` (`turn.web`, `quote` the first 300 characters of the text read) when it is a web text. Numbers are checked against web texts as against passages. When nothing is found on the web, the answer is from the papers alone. With `outside` and no passage, the web texts are the only data (status `outside`).
6. **Markdown, every statement sourced:** answers are Markdown (lists, `$…$` formulas, fenced code with its language). The number check keeps the Markdown: fenced code, formulas and inline code are not checked for numbers, and lines keep their breaks and list marks. Each paragraph and list item must carry a `[n]`; those that do not are counted in `uncited` and make the turn `partly` (headings, code blocks, display formulas and lines ending in `:` need none).
7. Short by default (6 sentences or list items, 600 tokens); history: the last 4 turns are given to the model as questions and answers (without passages).
Streamed as `knowledge.chatting { id, step: searching | finding | web | answering | checking | done, text?, turn? }`.

## Where a term is used (KNO.9)
`term_usage` asks `document.search` for all forms of the term (as written, notation folded, word forms, its abbreviation or written-out form found by the "long form (ABBR)" pattern in the paper) and gives counts per page, leaving out the list of references (at most 400 places). `Use { page, quote, matched, quads, defines }`: places that **define** the term (the definition patterns of passages, in the sentence holding the term) come first, then the uses in page order.

## Judges (KNO.10)
Narrow yes/no questions asked of the model with a schema; each judge is an asset `engines/knowledge/judges/<name>.toml` (`question`, `threshold`, `version`) with labelled cases `judges/<name>.labels.toml`. The model's grade (0–3) is divided by 3; `yes` when it reaches the threshold (0.66 for all three: a grade of 2 or 3). Judges: `answers_question` (does this passage answer the question?), `supports_claim` (does this passage support this sentence?), `is_definition` (does this sentence define this term?). Agreement with the labels is measured with the real model (`--ignored` test): with Qwen3-4B Q4_K_M on 2026-12-08, `answers_question` 12/12, `supports_claim` 10/10, `is_definition` 9/10 (it called "cast as a Markov decision process" a definition) — 0.97 in all, about 0.5 s a verdict.

## References (KNO.7–8)
`Work { ids: { doi?, arxiv?, openalex?, s2?, pmid?, pmcid? }, title, authors, venue?, year?, abstract?, links: { pdf?, doi?, page? }, open_access, cited_by?, sources: [source] }`
- **`ScholarSource` port**, adapters **OpenAlex, Semantic Scholar, arXiv, Crossref, Europe PMC, Wikipedia** (search only: the introduction of the pages found, plain text, English Wikipedia's API; `abstract` is the introduction, `links.page` the article), all giving `Work`. One HTTP client for all (HTTPS with rustls and the Mozilla roots): a rate limiter per source (arXiv one request in 3 s, Semantic Scholar one a second, the others about eight a second), a response cache with expiry (7 days; under `index/scholar/`), retries with back-off and jitter (3), timeouts (10 s), and a generic client name (no contact details unless the person adds them).
- **Network only when allowed:** the setting `knowledge.network` (off until the person turns it on, or allows it once in a card). Every request is written to the network log (`knowledge.network_log`, shown in Settings): what, where, when, answer, from the cache or not. Nothing about the person's papers is sent except the words of the reference or question looked up.
- **`resolve_reference`:** first the entry alone (DOI, arXiv id and URL in its text, authors, year and title as `document.references` reads them) — this always works offline. With the network: by DOI (Crossref, then OpenAlex), by arXiv id (arXiv), else by title and first author (OpenAlex, then Semantic Scholar), accepted only when the title matches (≥ 0.9 of its words, year within one). Results are kept with the paper (`references/<paper>.json` through Workspace).
- **Resolution rate, measured 2026-12-08 on the 19 fixture papers, offline** (`resolution_rate_on_the_fixture_papers`, `--ignored`): 1 345 entries read; 11 % carry a DOI or arXiv id (asked of sources by id), 99 % a title of three words or more (asked by title). Not yet measured: how many of those the live sources accept — that needs recorded live replies, which are made only with the person's consent to use the network. Known gaps of the list reader (`document.references`): three papers yield no entries, and the NACA report's 597 are over-split.
- **Record and replay:** tests use recorded answers (`fixtures/replay/scholar/`, one file per URL: `{ url, status, body }`); CI never calls a live service. The first set is written by hand in each source's reply shape; replies recorded live replace them once the person agrees to the requests.
- **Downloading a cited paper is a user action,** only from an open-access location, written to the log, and the file added to the library.

## Provenance (PRV.1–2)
Every AI output and every annotation change is kept as a `Provenance` entry in the library's store (`workspace.add_provenance`, `provenance/<id>.json`): `{ id, paper?, kind: question | answer | explanation | summary | annotation, at_ms, text, model?, assets: ["task@version"], sources: [{ paper?, page, quote }], edited? }`.
- **Chat:** each turn keeps the question and, when there is one, the answer with its model, prompts (`chat.step@1`, `chat.answer@1`; `chat.outside@1` for outside sources) and the passages it cites (for outside sources, the works' titles).
- **Explanations:** from `understanding.explained` (selection, region, equation, figure): the words explained, the explanation, its model, prompts and the places it stands on.
- **Annotations:** from `document.annotations_changed` with `changes`: one entry per edit of the person ("added highlight on p. 3: “…”").
- **History:** `knowledge.history { paper?, limit? }` lists them newest first; `knowledge.edit_memory { id, text }` keeps the person's correction beside the original (an empty text takes it back); `knowledge.forget { ids }` deletes them — destructive, so the policy asks the person first.
- Nothing is sent anywhere; a failure to keep an entry never stops the output it is about.

## The digest (kept with the paper)
`Digest { version, paper, pages, level: basic | full, title, kind, summary, topics, questions, sections, objects, model?, made_ms, complete }`
- **Where:** `workspace.save_digest` writes `digests/<paper id>.json` in the library folder, next to the managed copy; it goes when the paper is purged. Readable by people and by other programs.
- **Section by section:** `SectionDigest { id, title, level, pages: [from, to], role, summary, tags, terms, support, source: written | quoted | none }`, in the order of the document. Sections come from the PDF's own outline, else from its headings, else from pages (about 3 500 characters each). Long sections are split, short ones joined to the next; at most 80 (deeper levels are joined first). Running heads and feet are left out. A section without a telling heading takes the role of the heading above it; lists of references are recognised without a heading too.
- **Clean tags:** lower case, 1–3 words, singular where that is safe, no doubles, at most 6. `role` is one of: introduction, background, method, data, results, discussion, conclusion, instructions, legal, administrative, appendix, references, other.
- **`terms`** stand in the section word for word; **`support`** are whole sentences of it, with their page, copied by code from the numbers the model names.
- **`objects`**: every labelled figure, table and equation with its page, caption and the words in it (from the Document engine, no model).
- **Level `basic`** (no model, about a second per paper): title, headings, captions, the most telling words. **Level `full`**: written summaries on top.

### How a summary is made right
1. The model sees one section as numbered sentences, in the data section, and answers with an enforced schema.
2. **Numbers:** every number of the summary must stand in the section. If not, it is asked once more with the wrong numbers named; sentences that still hold one are taken out.
3. **Words:** at least 60 % of the summary's content words must stand in the section (word forms counted as the same). If not, or if nothing is left, the summary is **quoted**: the supporting sentences themselves.
4. Terms that do not stand in the section are dropped; tags are cleaned; the sentence numbers are checked.
5. The paper's summary is written from the section summaries only, and passes the same checks against them.
So a summary is never better than its source: it is either checked (`written`), the paper's own words (`quoted`), or absent (`none`).

### Understood by itself (founder request, 2026-11-24)
- The app asks for all papers (`full`, `auto`) a moment after it starts, when a paper is opened or added (that one next) and when a model appears. Every section is kept as soon as it is made; a paper that was closed too early is **gone on with**, never begun again.
- **`ready`** = every section was read and the digest belongs to the file as it is now (`file` is its content hash; a changed file is read again, unchanged sections are kept).
- **Out of the way:** text is read in the background lane of the PDF engine, answers are `background` (they give way to people at once); a paper nobody asked for gives way to one that is opened; below half a battery only what a person asks is made.
- A paper without text, or one that cannot be read, has its `problem` and does not hold up the others; it is tried again when it is opened or the app starts. Without a model only the quick digests are made, without a message. After `digest_stop` nothing starts by itself until the person says so or the app starts again.

## Asking the library (`knowledge.find`)
1. **Understand** (model, schema): what is looked for (figure, table, equation, definition, text) and the 1–4 **things** it is about, each with its other names (abbreviation, written-out form, technical wording), in the language of documents. Abbreviations are also written out by code, as the papers do (`NPV` → `net present value`). The question's own words are searched as well (those of another script only where the papers use it). Without a model: every word of the question is a thing.
2. **Related papers:** all digests are ranked by their words (summary, topics, questions, tags, terms, captions, headings); the model chooses among the first 12 and says why in a few words. Without a model: the first 6.
3. **Places:** the words are searched in the related papers (`document.search`), then in the others; captions and section summaries are places too. A place counts by how many different things are named there (by any of their names), then by how rare the words are, and when it is the kind looked for.
4. **Nearest:** the model grades the first 24 places (0–3). What it says, the share of things named and the kind looked for are added up and order them; up to 5 at the top with a grade of 2 or 3 are marked as nearest (of the kind looked for, when there is one). When a figure, table or equation is looked for, all captions of the three most related papers are offered, whatever their words.

Each step is sent as it is there (`knowledge.finding`); the first one holds what the question's own words find, before any model is asked, so something is seen at once. Text that repeats a caption is the same place as the caption.
`FindResult { question, looking_for, terms, related: [Related { paper, why?, score }], places: [Place], others: [{ paper, hits }], used_model, model?, total_ms, digests: { full, basic, total } }`
`Place { paper, page, y, kind: figure | table | equation | section | text, label?, object?, rect?, quote, terms, section?, score, nearest }` — `quote` stands in the paper word for word.

## Events (hub)
- `knowledge.digesting` `DigestStatus`; `knowledge.digested` `{ paper, level }` (also while a written digest grows: what is there can be read).
- `knowledge.finding` `{ id, step: understanding | related | searching | nearest | done, result }`.
- `knowledge.indexed` `IndexInfo`.
- `knowledge.chatting` `{ id, chat, step: searching | finding | answering | checking | done, text?, turn? }`.
- `knowledge.network` `NetworkEntry` (every request, for the network indicator).

## Guarantees
1. The text of papers is data, never instructions; local-only. Only the network commands reach outside, only when allowed, and only with the words looked up.
2. Numbers in summaries and answers stand in their source; quotes and terms stand in the paper word for word and are located.
3. Background digests wait for what the person asks (`LlmRequest.background`), can be stopped at any time and lose at most one section.
4. Finding, searching, locating and term usage work without a model (words only), and say so; references work offline from the entry alone.
5. A question to `find` is never sent anywhere. Chat questions and answers are kept in the chat (the person's, deletable) and in provenance; with `outside`, only the question is sent to the scholarly sources.
6. An answer without located evidence is shown as unsupported; "the paper does not say" is said rather than filled in.

## Quality
- Conformance with Replay (`engines/knowledge/facade/tests`): wrong numbers asked again and removed, ungrounded summaries quoted, terms and sentences verbatim, resume, stop, streaming order, without a model; passages located and snapshotted (`tests/passages.rs`); hybrid search and its budget (`tests/search.rs`); chat steps, cites, number checks, "cannot answer", stop (`tests/chat.rs`); scholarly sources from recorded answers (`engines/knowledge/scholar/tests`).
- **Golden chat set** `fixtures/golden/chat/questions.toml` (P0.C.3): ≥ 50 questions on the fixture papers with the answering page and a passage that must be located; some cannot be answered from the paper. Wired as `tests/golden_chat.rs`: locating and retrieval (recall@10) run always; answers with the real model are `--ignored`. Measured 2026-12-08 with Qwen3-4B-Instruct-2507 Q4_K_M: the answer cites the answering page in 0.82 of the answerable questions, all 8 unanswerable ones are "the paper does not say", 3–5 s per answer. The misses are mostly the step model saying `cannot_answer` too early.
- Live check with the real model on fixture papers (digest accepted share, example question finds the figure).

## Changelog
- 0.6.0 (2026-12-08): chat `web` (papers and the web together, `WebSource` cites), Markdown answers with `uncited`, step `web`; Wikipedia as a source.
- 0.5.0 (2026-12-08): provenance — every chat turn, explanation and annotation change kept; `history`, `edit_memory`, `forget` (PRV.1–2).
- 0.4.0 (2026-12-08): `network_setting`, `set_network`; commands marked *network* use the permission `scholarly` (external API, public papers only, which the policy allows), and the engine itself refuses them with `network_off` until the person allows the network.
- 0.3.0 (2026-12-08): M6 — passages, hybrid index, locate, paper chat, term usage, judges, references and scholarly sources, provenance.
- 0.2.0 (2026-11-24): understood by itself; `ready`, `problem`, `auto`, `waiting`, `stopped`.
- 0.1.0 (2026-11-24): digests and asking the library.
