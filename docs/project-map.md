# Project map

The short memory of the project: what exists, how it works, where it lives, what went wrong before. It is made to be **searched, not read**.

- `cargo xtask topics` lists every topic with its search words; `cargo xtask topics search` prints one and what it connects to.
- `cargo xtask topics --changed` prints the topics a change touches, what to read with them, and the checks to run.
- Without the tool: `grep -n -i "tags:.*zoom" docs/project-map.md`.

How to work with it:
1. Find the topic. Read it, the contract or note it names, and the topics under `connects:`, so the parts stay consistent.
2. Follow the recipes under `practice:` (`docs/best-practices.md`, `cargo xtask practices <recipe>`): they say what to do every time for a page, a pop-up, a dialog, a command, an engine, a bug, a release …
3. Write a new best practice under its own topic (`best:`), and in the recipe when it holds for every thing of that kind, with the test that proves it; write that test and see it fail once.
4. Run the checks of the changed topics. `cargo xtask release` runs everything and builds the installer only when all of it passes; CI runs what needs no desktop.

Rules: one topic = one `## #tag`, with `tags:`, `connects:`, `practice:`, `best:` (each names its test) and `check:`. The details stay in the contracts, ADRs and design notes. A change that makes a line wrong updates it in the same commit. `cargo test -p xtask` checks paths, connections and tests.

---

## #start Where to begin
tags: overview, layout, rules, plan, milestones, status
connects: #commands #git #bus
practice: command engine bug
- Governing plan: `../ElectroPaper-Lab-Plan.md` (Draft 2.2); phases and milestone status: `../plans/phase-1-reader-mvp.md`.
- Order of work: docs first (plan, contract, ADR, design note), then code, then tests.
- Layers: `foundation/` → `engines/<name>/{contract,core,adapters,facade}` → `hosts/` → `ui/`. Engines know each other only through contracts, over the bus (`cargo xtask arch-check`).
- UI rules are binding: `docs/design/design-language.md`. Interface language is English only until Phase 3.
- Done: M1, M2, M3, MD, M4 (open M4 items in the plan). Running: M5 (#inference, #explain); from M6 already there: #knowledge (first slice).
- Planned, Stage E (founder request 2026-12-16): the **Connections** engine — papers linked by equations (normal forms and reductions), methods under other names in other fields, problems, data and sources, each edge typed and explained on hover, from Wikipedia knowledge packs (Core ~5,000 pages, then field packs) and always the cited sources; design `docs/design/connections-2026-12-16.md`, steps E0–E12 in `docs/design/plan-2026-12-12-m6-m8.md` §8b. Its topic is `#connections`.
- best: layers are checked by a tool, not by review — `test:clean_graph_passes` `test:breaking_the_engine_order_fails`
check: `cargo xtask arch-check`

## #commands Build, test, run
tags: build, cargo, test, lint, clippy, gen, e2e, installer
connects: #start #natives #git
practice: test release
- `cargo xtask fetch-natives <name…>` and `cargo xtask fetch-models` fill `.natives/`; `cargo xtask gen` writes schemas and TypeScript bindings; `cargo xtask arch-check` checks layering.
- Lint is `-D warnings`, clippy pedantic, unsafe forbidden; also `cargo machete` and `cargo deny check`.
- UI: `npm run build`/`lint` in `ui/`; design tokens only (a raw colour fails the lint).
- End-to-end: `node e2e/<suite>.mjs <reader.exe> <scratch> <out>`; one `.mjs` per suite in `e2e/` (`lib.mjs` is shared).
- Test runs of the app set `EP_DATA_DIR` (own data, no single-instance).
- PDFs passed at launch open as papers (`hosts/reader/src-tauri/src/shell.rs`); each launch is logged with the files and the program that started the app (`foundation/os-windows/src/launch.rs`, `reader.jsonl`, message `launch`). The installer registers PDFs as `ElectroPaper.PDF`, a file type of its own (`tauri.conf.json`), not a shared "PDF document".
- best: what started the app is in its log — `test:the_program_that_started_the_tests_is_found`
- best: recipes are complete, proven and followed — `test:practices_are_complete_and_proven`
- best: the map stays true: paths, connections and tests it names exist — `test:project_map_is_current`
- best: run the checks of changed topics only (`cargo xtask topics --changed`); all of them before a push — `test:only_the_topics_of_changed_files_are_checked`
check: `cargo test -p xtask`

## #git Commits and history
tags: commit, push, hook, ci
connects: #start #commands
practice: release
- Remote `mtahator/electrolab`, branch `main`. Never skip the hooks (`--no-verify`).
- CI: Windows full, Ubuntu and macOS compile + core tests. A job "not acquired by a runner" is capacity: re-run it.
- best: an installer comes only from committed code that passed every check — `test:a_release_stops_at_the_first_failure` `test:every_suite_is_part_of_a_release`
- best: the product name lives in one place — `test:slug_and_templates`
check: `cargo deny check` · `cargo xtask practices`

## #bus Commands, events, streaming
tags: event log, chain broken, hash, bus, command, event, hub, cancel, progress, allowed-commands
connects: #inference #explain #search
practice: command
- A command is a typed handler (`foundation/bus/src/bus.rs`); partial results are hub events with the caller's id (`document.searching`, `inference.token`, `understanding.explaining`).
- The window may call only what `hosts/reader/src-tauri/allowed-commands.json` lists. Forgetting it is the usual "works in tests, fails in the app".
- A call can carry its own id so the window can cancel it (`bus_cancel`).
- best: a cancelled call ends and says so — `test:cancel_stops_the_answer`
- best: the event log survives any number and any damage; large inputs are kept by size and hash — `test:any_number_survives_being_written_and_read` `test:a_broken_log_is_kept_aside_and_work_goes_on` `test:large_inputs_are_recorded_by_size_and_hash`
check: `cargo test -p ep-bus`

## #pdfium PDF engine and lanes
tags: pdfium, render, lane, priority, background, worker, slow
connects: #text #viewer #search #ocr
practice: engine fact longwork
- One PDFium worker thread per process, shared by every `PdfiumBackend` (two starts crashed). Two queues: interactive first, background second (`engines/document/adapters/pdfium/src/lib.rs`).
- Background work runs inside `ep_document_core::pdf::background(|| …)`.
- Cheap `sizes()` for layout; per-page `page_geom()`; the whole-document geometry is read in chunks of 4 pages.
- Why: previews and preparation once made a 759-page book wait 16–28 s. Rules R1–R8: `docs/design/review-2026-11-15-large-documents.md`.
- best: what the reader waits for goes before background work — `test:interactive_requests_go_before_background_work`
- best: bad files give typed errors, never a crash — `test:bad_input_is_typed_not_a_crash`
- Page pictures are kept in a few sizes, not one per width asked (rules: `engines/document/core/src/sizes.rs`; cache entry and daily sweep: `engines/document/facade/src/renders.rs`). Was wrong until 2026-11-29: zooming step by step stored up to 97 pictures of one page (1.9 GB of a 3.4 GB cache).
- best: what exists is used again; a picture is drawn only when no kept one is sharp enough — `test:zooming_step_by_step_keeps_a_few_sizes_of_a_page` `test:going_back_and_forth_between_two_zooms_draws_nothing_new` `test:a_page_is_kept_in_a_few_sizes_while_zooming`
- best: a reused picture is never less sharp than asked — `test:a_picture_is_never_narrower_than_asked_and_at_most_twice_as_wide`
- best: what nothing uses goes, what is used stays — `test:old_and_unused_pictures_are_swept_and_used_ones_stay` `test:only_old_unwanted_blobs_are_removed` `test:retain_keeps_what_is_wanted_and_drops_broken_entries`
check: `cargo test -p ep-document-adapter-pdfium` · `cargo test -p ep-document-core sizes` · `cargo test -p ep-document --test pdf`

## #pages Page sizes and directions
tags: page size, landscape, portrait, rotate, mediabox, cropbox, inherited, squeezed, stretched, mixed
connects: #pdfium #viewer #text #annotations #print
practice: fact panel
- One source: PDFium's own page box (`geom` in `engines/document/adapters/pdfium/src/lib.rs`), which applies crop box and inheritance; the fast sizes come from the same box. Drawing on the screen: `ui/reader/src/viewer/layout.ts`.
- Was wrong until 2026-11-24: a box inherited from the document was replaced by the turned size and turned again, only after preparation, so landscape pages were squeezed on reopening.
- best: two ways to get a fact are tested against each other, on every kind of input — `test:quick_sizes_and_full_geometry_agree`
- best: a fact does not change when background work finishes — `test:page_sizes_stay_the_same_after_preparation`
- best: a part that shows one document starts anew for another one — `test:thumbnails_keep_the_shape`
- best: a page's box, drawing and thumbnail have one shape, also in split view and after reopening — `test:pages_keep_their_own_shape`
check: `cargo test -p ep-document-adapter-pdfium` · `node e2e/pages.mjs <reader.exe> <scratch> <out>`

## #text Page text and preparation
tags: text, analysis, preparation, stages, cache, single flight, persian, right-to-left, rtl, bidi, reading order
connects: #pdfium #search #ocr #labels #equations
practice: fact longwork
- One text extraction per page shared by search, preparation and the text layer; one analysis per file at a time (`engines/document/facade/src/intel.rs`).
- Stages: text → OCR → outline → objects → links → equations. "Prepared" is published before the slow equations stage too.
- Bump `INTEL_IMPL` when results change, or old caches are served.
- Right-to-left lines are read again from where their letters stand (`engines/document/core/src/rtl.rs`, ADR-003): PDFium gives most Persian words with their letters reversed, English inside them word by word from the right, both brackets as `)`, and ends a line around a raised citation. Anything that walks along a line (hit boxes, quads, the text layer) goes both ways.
- Was wrong until 2026-12-17: Persian text came in PDFium's order, so find, copy, quotes and passages of Persian papers were garbled. Passages indexed before keep the old text until the paper is indexed again.
- best: text is in reading order whatever its direction, with numbers, English and brackets inside — `test:right_to_left_text_is_read_in_logical_order` `test:numbers_and_english_in_a_persian_line_keep_their_order` `test:a_raised_citation_keeps_its_place_in_the_line` `test:persian_text_is_read_in_order_and_found`
- best: text can be selected on a large book at once — `test:text_selectable`
- best: documents that are not papers get nothing academic invented — `test:non_academic_documents`
check: `cargo test -p ep-document --test intel` · `cargo test -p ep-document-core rtl` · `cargo test -p ep-document --test pdf`

## #search Search and the find bar
tags: search, find, ctrl+f, stream, hits, next, previous
connects: #text #viewer #bus #explain
practice: command longwork panel
- `document.search` streams: 12 pages a batch, nearest page first; a newer search in the same group cancels the old one.
- There is one search: Ctrl+F and the side panel share `ui/reader/src/viewer/find.ts`.
- User rule: results appear at once and the count grows; never wait for the whole run.
- best: hits arrive while the search runs — `test:find_streams`
- best: limits cut hits, never counts — `test:limits_cut_hits_but_not_counts`
- best: a hit is one box per line in either direction — `test:a_right_to_left_hit_is_one_rectangle_per_line`
check: `cargo test -p ep-document-core search`

## #labels Captions, figure and table numbers
tags: caption, figure 2.3, label, contents, continued
connects: #text #equations #viewer
practice: fact
- The CAPTION rule in `engines/document/core/src/intel/layout.rs` takes multi-level numbers (2.3, A.1, S2, IV), rejects sentences and "(Continued)"; contents merge by label.
- Without the layout model, `caption_area()` finds the picture.
- best: a label keeps its printed number; a sentence is not a caption — `test:labels_keep_the_printed_number_and_sentences_are_not_captions`
check: `cargo test -p ep-document-core intel`

## #golden Measuring references, citations, mentions and boxes
tags: golden, labels, intel-score, connections-score, precision, recall, citation styles, fixtures
connects: #text #labels #references #objects
practice: fact test data
- Hand-checked labels for four papers of four citation styles (numeric brackets, superscripts, author–year with year suffixes and corporate authors, the PDF's own links): `fixtures/golden/intel/*.toml`, papers listed in `fixtures/papers.toml`; two publishers refuse scripted downloads, so those two are copied by hand (`manual = true`).
- `cargo xtask intel-score [--paper <name>]` runs `engines/document/facade/tests/intel_score.rs` and writes `target/intel-score.json`; set `EP_MODELS_DIR` for the layout model. Baseline and how the labels were made: `docs/design/review-2026-12-12-intel.md`.
- Rule: a change to references, citation markers, mentions or figure/table boxes reports the score before and after (plan-2026-12-12-m6-m8.md §4.3).
- best: the scorer counts hits, misses and extras the same way for every measure — `test:the_scorer_counts_hits_misses_and_extras`
- Connections (Stage E0): `fixtures/golden/connections/methods.toml` (one method under its names in other fields, with the relation: equivalent, special case, generalisation, variant) and `pairs.toml` (fixture papers with the expected edge type, pairs that must not connect, and the two cross-field pairs of the design: BEM for Laplace ↔ steady heat conduction, POD ↔ PCA). `cargo xtask connections-score` (`xtask/src/connections_score.rs`) reads the engine's `target/connections-methods.json` and `target/connections-pairs.json`; without them every golden item is a miss. Writes `target/connections-score.json`.
- best: the connections golden sets name only known relations, edge types and fixture papers, and score as all misses without an engine — `test:connections_golden_sets_are_consistent` `test:connections_score_without_an_engine_is_all_misses` `test:connections_score_counts_relations_in_either_order` `test:connections_score_takes_the_strongest_edge_and_the_top_five`
check: `cargo test -p ep-document --test intel_score` · `cargo xtask intel-score` · `cargo xtask connections-score`

## #links Citation markers, mentions and page furniture
tags: citation marker, superscript, author year, et al, 2020a, corporate author, pdf link, mention, figure 3b, supplementary, extended data, appendix, theorem, running head, page number, furniture
connects: #golden #labels #text #references
practice: fact
- Furniture (running heads and feet, page numbers, side strips, "Downloaded from …"): `engines/document/core/src/intel/furniture.rs`; left out of headings, references, objects and knowledge passages (blanked with spaces in `engines/knowledge/facade/src/digest.rs`, so offsets stay). `document.furniture` lists it.
- Markers: `engines/document/core/src/intel/mentions.rs` — brackets and "Refs.", raised small numbers from character boxes (not units, not author marks), author–year groups (year letters, several years, organisations by `Reference.aliases`, second author when two share a name), narrative "Smith et al. (2020)", then the PDF's own links (`add_link_markers`) fix a guess or add a marker. Names compare by `fold()` (accents and marks dropped).
- Mentions: every number is a `MentionTarget` with its panel; supplementary and past-the-last numbers say `missing`; a caption's own label is not a mention. The facade (`engines/document/facade/src/intel.rs`, `mentions()`) fills each target's object.
- References end at end matter (acknowledgements, data availability …) and know year letters and aliases: `engines/document/core/src/intel/references.rs`.
- best: running heads, page numbers and side strips are furniture — `test:headers_page_numbers_and_side_strips_are_furniture`
- best: author–year groups with year letters, organisations and second authors — `test:author_year_groups_with_letters_organisations_and_second_authors`
- best: raised small numbers are citations, units and affiliations are not — `test:raised_small_numbers_are_citations_but_units_and_affiliations_are_not`
- best: the PDF's own links confirm and add markers — `test:the_pdfs_own_links_confirm_and_add_markers`
- best: ranges, lists, panels and material outside the PDF — `test:ranges_lists_panels_and_material_outside_the_pdf`
- best: end matter, year letters, organisations and broken DOIs — `test:end_matter_year_letters_organisations_and_broken_dois` `test:a_first_line_split_in_two_does_not_start_an_entry_below_it`
- best: pictures of one figure join it, logos and running-head pictures are furniture, a table the model missed is taken from under its caption — `test:panels_join_their_figure_and_logos_are_furniture`
- best: furniture is blanked in passages and offsets stay — `test:furniture_is_blanked_and_offsets_stay`
- best: a mention naming several things shows them one at a time with arrows and ← / →, and says when one is not in this PDF (`ui/reader/src/intel/MentionPeek.tsx`, layout part `peek_range`) — `test:a mention steps through every thing it names, round at both ends` `test:the popover opens on the first thing in the paper; material outside it still gets an underline`
- The language model reviews links (plan A6): `understanding.review_links` in `engines/understanding/facade/src/links.rs` checks author–year, narrative and PDF-link markers (tasks `links.check`, `links.confirm`) and finds missed citations (`links.find`); corrections are Document link overrides (`document.set_link_overrides`), applied in `citation_markers` / `mentions`, undone with `document.clear_link_override`. Reader: `ui/reader/src/intel/review.ts` (runs after preparation; Settings → Assistant → *Check links with the language model*), card footer in `Peek.tsx` (sparkles, reason, Undo / Keep), dashed underline when unsure.
- best: a link changes only when the model says so twice; a missed citation is kept only when the sentence has the entry's surname and year — `test:a_wrong_link_confirmed_twice_changes_and_a_missed_citation_is_added` `test:agreement_keeps_the_link_and_a_disputed_one_is_only_marked_unsure`
- best: an entry the rules could not read is read by the model, keeping only fields found in the entry, and they fill only empty fields — `test:an_entry_the_rules_could_not_read_is_read_and_only_what_is_in_it_is_kept` `test:read_fields_fill_only_what_the_rules_left_empty`
- best: a change must fit the name and year at the marker itself — `test:a_change_must_fit_the_words_at_the_marker_itself`; on the golden papers with the real model nothing gets worse — `test:review_score` (`cargo xtask intel-score --review`)
- best: corrections change, add and doubt markers, and Undo brings back what the rules found — `test:corrections_change_add_and_doubt_markers_and_go_with_undo`
check: `cargo test -p ep-document-core intel` · `cargo test -p ep-understanding --test links` · `cargo xtask intel-score`

## #equations Equations and LaTeX
tags: equation, latex, formula, pix2tex, katex, refinement
connects: #text #labels #models
practice: fact longwork ai
- Shown as pictures at once; LaTeX-OCR (optional, 170 MB) adds LaTeX in the background: `engines/document/adapters/onnx/src/formula.rs`, ADR `docs/adr/ADR-015-formula-recognition.md`.
- Resampling must match Pillow exactly, or the LaTeX changes.
- Later, not built: a refinement loop with a small vision model (plan P2.EQR).
- best: an equation is shown whole — `test:equations_are_whole`
- best: the LaTeX equals the reference implementation's — `test:same_latex_as_the_reference_on_the_spike_crops`
check: `cargo test -p ep-document-adapter-onnx`

## #ocr Scanned pages
tags: ocr, ppocr, scan, unlimited-ocr, oxr, english
connects: #text #models #natives
practice: fact file
- PP-OCRv5 on ONNX Runtime, shipped, offline, same on every device: `docs/adr/ADR-013-open-offline-ocr.md`. Only English is tested and promised.
- Tried and not used: OXR (`docs/adr/ADR-016-oxr-page-parser.md`), Unlimited-OCR Q4_K_M (`docs/adr/ADR-017-unlimited-ocr.md`).
- Compare another OCR on the same pages: the ignored test `ocr_bench` in `engines/document/facade/tests/intel.rs`.
- best: a scanned page becomes searchable, the scan is kept — `test:ocr_makes_a_scanned_page_searchable`
check: `cargo test -p ep-document --test intel ocr_makes`

## #models Optional models and settings
tags: model, download, settings, install, egret, group
connects: #equations #ocr #inference #natives
practice: file setting
- Page models: `engines/document/facade/src/models.rs` (`group_of`; the host downloads and removes a whole group, pinned by SHA-256).
- Layout (Egret-medium) and LaTeX-OCR are optional: asked by the installer, changed in Settings.
- Language models: #inference.
- best: without an optional model the app still works and offers it — `test:no_model_offer_and_text_links`
check: `node e2e/intel.mjs <reader.exe> <scratch> <out>`

## #natives Native libraries
tags: natives, onnxruntime, nuget, llama.cpp, pdfium, dll
connects: #models #ocr #inference #commands
practice: file release
- `natives.toml` pins URL and SHA-256; `xtask/src/natives.rs` unpacks; a `files` map copies chosen files out of a package.
- ONNX Runtime comes from NuGet: its GitHub releases went offline on 2026-11-17.
- `chrono` (through pdfium-render) is an accepted "unmaintained" advisory in `deny.toml`.
- best: operating system code stays in its adapters — `test:finds_cfg_and_std_os`
check: `cargo test -p xtask` · `cargo xtask fetch-natives pdfium onnxruntime llama-cpp-vulkan`

## #viewer Pages, previews, zoom, motion
tags: viewer, scroll, zoom, pinch, touch, blur, preview, thumb, restore
connects: #pdfium #annotations #search #explain
practice: page longwork fact
- `ui/reader/src/viewer/Viewer.tsx`; previews ±40 pages in the background lane (`previews.ts`), two interactive and two background slots (`queue.ts`).
- Blur only when flying over pages (speed over 100 ms and more than a page); none at rest.
- Zoom keeps the point under the pointer; pinch on touchpad (Ctrl+wheel) and touch. Touch laptops are always supported (design language §17.8).
- `.link-layer` must not take pointer events, or highlighting breaks. Restoring a place waits for the layout (`restoreTo`).
- best: zoom keeps the point under the pointer — `test:wheel_zoom_at_pointer` `test:pinch_zoom_touchpad` `test:pinch_zoom_touch_screen`
- best: blur only in flight — `test:motion_blur_only_in_flight`
- best: nothing covers the text — `test:text_not_covered`
- best: pages are kept by their number; scrolling, zooming and a new window size never make them anew — `test:a_selection_survives_scrolling`
check: `node e2e/large.mjs <reader.exe> <scratch> <out>` · `npm run lint` · `node e2e/reader.mjs <reader.exe> <scratch> <out>` · `node e2e/perf.mjs <reader.exe> <scratch> <out>`

## #selection Selecting and copying text
tags: select, selection, copy, blue, text layer, caret, font
connects: #viewer #annotations #text #explain
practice: fact test
- Invisible words over the drawing (`ui/reader/src/viewer/Page.tsx`) are fitted to the printed word with a horizontal scale (`ui/reader/src/viewer/textfit.ts`); they only find letters under the pointer.
- The blue bands are drawn from the engine's character boxes (`selectionRows` in `ui/reader/src/annotations/geometry.ts`); the browser's own selection colour is off.
- Each word takes its own direction (`dir="auto"`): in a left-to-right span the browser put the start of a Persian word at its left edge, so a drag from the right of a line skipped the first word.
- Was wrong until 2026-11-24: interface font never fitted, heights not updated on zoom, copy took whole words.
- best: what is blue is what is copied, letter for letter — `test:blue_is_what_is_copied`
- best: words are fitted to print at every zoom — `test:words_fit_the_print` `test:words_fit_after_zoom`
- best: the pointer finds the printed letter — `test:pointer_finds_the_letter`
- best: a drag across Persian words copies them in reading order — `test:a_persian_selection_copies_in_reading_order`
- best: pages are kept by their number; scrolling, zooming and a new window size never make them anew — `test:a_selection_survives_scrolling`
check: `node e2e/selection.mjs <reader.exe> <scratch> <out>`

## #annotations Highlights, notes, selection bar
tags: highlight, annotation, comment, selection bar, notes, undo
connects: #viewer #explain
practice: popup panel data
- Selection as character ranges: `ui/reader/src/annotations/selection.ts`; the bar: `ui/reader/src/annotations/SelectionBar.tsx`; saving into the PDF: ADR `docs/adr/ADR-006-annotation-model-and-writer.md`.
- Notes and "Add to notes" chips: `ui/reader/src/notes/state.ts`. A quote waits in `ui/reader/src/notes/quotes.ts` until the notes editor of its paper takes it, once. Until 2026-12-17 the last quote stayed in a signal and every editor that opened (the panel closed and opened, another paper and back) added it again.
- Keys pressed in the page go to the page only when `pageTakes` (`ui/reader/src/viewer/keys.ts`) says so: a comment, reply or free text keeps typing and caret keys (as `fieldKeeps` in `ui/kit/src/keymap.ts`), a focused button keeps Space. Until 2026-12-17 the page took Space, Home, End and the page keys from a comment being typed.
- Commands (keys, the palette, the More menu) act on the paper on screen, `paperOnScreen()` in `ui/reader/src/shell/session.ts`: none behind the Library. A mark's card closes when its paper is no longer shown in a pane (`papersShown()`) and a peek card when another paper comes on screen (`App.tsx`), so Delete never removes a mark nobody sees. Until 2026-12-17 they acted on the active tab behind the Library (Ctrl+Z undid a highlight unseen, Ctrl+P printed the hidden book), and Delete removed a mark picked in a tab left behind.
- best: a mark is stored at once and survives a restart — `test:annotations_after_restart`
- best: a field in the page keeps its keys — `test:a_field_in_the_page_keeps_its_keys`
- best: a comment is stored after a pause and when its card closes, however it closes (`ui/reader/src/annotations/draft.ts`); until 2026-12-17 only on leaving the field, so Esc lost it — `test:a_comment_is_kept_when_the_card_closes`
- best: a failed edit changes nothing — `test:failed_edit_changes_nothing`
- best: a quote goes into the notes once — `test:a_quote_goes_into_the_notes_once`
- best: commands act on the paper on screen — `test:commands_act_on_the_paper_on_screen`
check: `node e2e/annotations.mjs <reader.exe> <scratch> <out>`

## #notes-writing Writing notes: formatting, formulas, hints, Continue
tags: notes, markdown, writing help, cheat sheet, notes history, earlier versions, restore, formula, math, latex, mathml, hint, autocomplete, continue, suggestion, ghost text, task list, checkbox, numbered list, code block, syntax highlighting, copy code, table
connects: #annotations #explain
practice: popup data
- Design: `docs/design/notes-writing.md`; contract: `engines/understanding/CONTRACT.md` (`math_markup`, `math_words`, `continue_notes`).
- LaTeX to MathML in Rust: `engines/understanding/core/src/mathml.rs`; hints and Continue: `engines/understanding/facade/src/notes.rs`.
- Editor: `ui/reader/src/notes/NotesEditor.tsx` (formatted lines), `ui/reader/src/notes/math.ts` (drawn formulas, hints), `ui/reader/src/notes/continue.ts` (the grey suggestion); pure helpers in `ui/reader/src/notes/writing.ts`.
- best: drawn formulas are escaped and an unknown command is shown, never dropped — `test:broken_input_is_closed_and_escaped`
- best: the notes and the paper are data, never instructions; nothing is written without Tab — `test:continue_reads_the_notes_and_the_paper_as_data_and_writes_nothing`
- best: a line is formatted once the cursor leaves it and shows what was typed when it comes back — `test:formatted_when_the_line_is_left` `test:the_line_being_edited_shows_what_was_typed`
- best: a formula hint fills its places in order, the paper's own symbols first — `test:formula_hint_fills_its_places`
- One Markdown for notes and answers (`ui/reader/src/text/`): `syntax.ts` (GitHub Markdown plus `$…$`/`$$…$$`, also the editor's parser), `blocks.ts` (answers read into plain blocks, never HTML), `RichText.tsx` (drawn), `code.ts` and `guess.ts` (code coloured like VS Code through `@codemirror/language-data`, the language guessed when the fence has none), `math.ts` (one formula cache for the window). Colours: tokens `--code-*`, `--web` in `ui/kit/src/tokens.css`.
- best: Markdown is read into blocks — headings, lists, tasks, tables, code and formulas — and links are only web or mail addresses — `test:headings, emphasis, inline code and links are read; other addresses stay words` `test:formulas are formulas: Markdown inside them is not formatting, prices are not formulas` `test:bullets, numbered priorities and tasks are lists` `test:fenced code keeps its text and language; a table keeps its alignment`
- best: the language of unlabelled code is guessed — `test:the language of unlabelled code is guessed`
- best: in notes, numbers are badges, tasks are boxes a click ticks, code is coloured under a header with Copy — `test:lists_tasks_and_code_formatted_and_a_task_ticks`
- Earlier versions: `ui/reader/src/notes/NotesVersions.tsx` (a view of the Notes tab, notes-writing §7); `workspace.notes_version` reads one before it is restored.
- best: earlier versions are listed by day in plain words, opened formatted and restored as a new version — `test:earlier_versions_listed_by_day_opened_and_restored` `test:paper_notes_save_history_restore_and_restart`
- Writing help: `ui/reader/src/notes/help.ts` (every command, as data) and `ui/reader/src/notes/NotesHelp.tsx` (the dialog, notes-writing §8).
- best: the help lists every command with what to type and how it looks, drawn by the same engine, and finds them by words — `test:the writing help: every group has rows and every example is read as the block it names` `test:the writing help is found by name, explanation and what is typed` `test:writing_help_opens_with_f1_finds_and_draws_examples`
- best: tall formulas (fractions, roots, sums with bounds) get room, so neighbouring lines never touch — `test:tall_formulas_get_room_and_never_touch`
check: `node e2e/notes.mjs <reader.exe> <scratch> <out>`

## #layout Sizes, dialogs and Settings
tags: layout, dialog, settings, sheet, overflow, spill, width, scroll, text size, small window, panels
connects: #viewer #models #inference #print #library
practice: page popup dialog panel setting
- Rules: design language §5.4 and §9.9; where they come from: `docs/design/review-2026-11-24-layout.md`.
- One `Dialog` in `ui/kit/src/components.tsx`, sizes in `ui/kit/src/kit.css` (440, sheet 640); the body scrolls. Settings: `ui/reader/src/shell/Settings.tsx`.
- The paper keeps 320 px; side panels give way in `ui/reader/src/shell/frame.ts`.
- Focus mode (F11, `focusMode` in `ui/reader/src/shell/frame.ts`) marks the app root `focus-mode`, and `bar-shown` while its top bar is back at the top edge (`App.tsx`, `reader.css`). The root holds every part, so a class on it never shares a name with a part's class. Until 2026-12-17 the bar's class was `peek`, which made the whole window the hover card's `position: fixed` box: 0 px wide, and the page went blank.
- `ui/kit/scripts/widths.mjs` refuses widths on content (`pnpm lint`); a new surface is added to its list.
- best: the container owns the width, nothing spills — `test:nothing_spills_out_of_its_box`
- best: no control is cut off, nothing leaves the window — `test:no_control_is_cut_off` `test:nothing_leaves_the_window`
- best: controls do not touch — `test:controls_do_not_touch`
- best: the paper keeps its room — `test:paper_keeps_room`
- best: the app's state classes belong to no part; focus mode's top bar comes back without moving the page — `test:the_app_state_classes_belong_to_no_part` `test:focus_mode_top_bar_keeps_the_page`
- Settings in pages (design §17.19): Appearance, Assistant, Language model (graphics card first), Page models, Sources; every page stays in the document, hidden when not shown.
- best: the Language model page with its graphics card fits at every size — `test:every_part_opens`
- best: every part is checked, at every size — `test:every_part_opens`
check: `node e2e/layout.mjs <reader.exe> <scratch> <out>` · `npm run lint` · `node e2e/screens.mjs <reader.exe> <scratch> <out>`

## #print Printing
tags: print, ctrl+p, dialog
connects: #viewer #annotations
practice: dialog fact
- `ui/reader/src/shell/Print.tsx`: pages are drawn as images into a print-only layer, then the standard dialog. Never print the window.
- The Windows "print" verb fails (the Reader is the default PDF app and registers only "open").
- More print features are written down (design language §17.9) and not built until asked.
- best: exactly the chosen pages are printed — `test:print_prints_the_chosen_pages`
check: `node e2e/library.mjs <reader.exe> <scratch> <out>`

## #library Library
tags: library, covers, rename, remove, undo, add pdf, import, drop, open with, attach, not a pdf
connects: #start #annotations
practice: page data file
- `ui/reader/src/shell/LibraryView.tsx`: list and cover views, rename, remove with Undo. Removed papers are purged when the library is next opened (`engines/workspace`).
- Undo of a removal (and of a move or a sort) is offered 10 s in a toast that waits while it is pointed at or focused (`countdown` in `ui/kit/src/countdown.ts`, `showToast(text, action, ms)`); Ctrl+Z on the Library undoes the last change too, once (`libraryUndo` in `ui/reader/src/shell/undo-slot.ts`, the `annot.undo` action in `App.tsx`). Until 2026-12-17 every toast went after 5 s, even while pointed at, and Ctrl+Z did nothing there.
- Adding PDFs (Add PDF, a drop, open-with, files waiting at start: `importAndOpen` in `App.tsx`) and attaching files (`attachFiles` in `ui/reader/src/intel/attachments.ts`) take each file on its own (`eachFile` in `ui/reader/src/shell/batch.ts`); the files that failed are named in one message with why (`whyNot` in `ui/reader/src/library.ts`). Until 2026-12-17 the first bad file stopped the rest, nothing opened, and the message was the engine's, with the full path.
- best: a removed paper can be brought back until the library is next opened — `test:remove_restore_and_purge_on_next_open`
- best: each file of a batch is added on its own — `test:each_file_of_a_batch_is_added_on_its_own`
- best: Undo waits while it is held and is done once, from the toast or Ctrl+Z — `test:a_toast_waits_while_it_is_held` `test:the_last_library_change_is_undone_once` `test:undo_stays_10_s_and_ctrl_z_undoes_a_removal`
check: `cargo test -p ep-workspace` · `pnpm -r test` · `node e2e/library.mjs <reader.exe> <scratch> <out>`

## #lab-bridges Bridges to the Lab (C12, P1.M7.BRG.2–3)
tags: lab, realization, from selection, experiment from method, paper view, embed, method panel
connects: #add-to-project
practice: engine
- `realization.from_selection` (`engines/realization/contract`, contract 0.1.0, experimental; `engines/realization/CONTRACT.md`): the Phase 1 stub `ep-realization` answers `not_available`; the CLI registers it (schema in `spec/schemas`), the Reader does not.
- The Reader asks its host which bridges are on (`host_bridges` in `hosts/reader/src-tauri/src/main.rs`, `ui/reader/src/shell/bridges.ts`); *Make an experiment from this method* shows only when the Lab's engine is on the bus.
- `<PaperView>` (`ui/reader/src/embed/PaperView.tsx`, package export `@electropaper/reader-ui/embed`) with a method panel slot, hidden unless the host shows it; a test host embeds it (`ui/reader/src/embed/TestHost.tsx`).
- best: from selection is on the bus and waits for the lab — `test:from_selection_is_on_the_bus_and_waits_for_the_lab`
- best: other hosts embed the paper view through the package's export — `test:other hosts embed the paper view through the package's export`
- best: the Reader keeps the method panel hidden — `test:the Reader keeps the method panel hidden`
check: `cargo test -p ep-realization` · `node --test ui/reader/tests/embed.test.mjs` · `pnpm -C ui/reader typecheck` (the test host)

## #translate Translate selection (C12, P1.M7.UI.2)
tags: translate, english, foreign language paper, selection, numbers check
connects: #ai-outline
practice: command panel
- `understanding.translate` (`engines/understanding/facade/src/translate.rs`; understanding contract 0.9.0): the selection into English with the local model; English already comes back as it is; numbers of the selection missing from the translation are named (`engines/understanding/core/src/translate.rs`).
- UI: *Translate to English* in the selection bar and the right-click menu; a card by the selection (`ui/reader/src/intel/TranslateCard.tsx`).
- best: numbers of the passage come back in its translation — `test:numbers_of_the_passage_come_back_in_its_translation`
- best: a selection comes back in english with its numbers — `test:a_selection_comes_back_in_english_with_its_numbers`
check: `cargo test -p ep-understanding-core translate` · `cargo test -p ep-understanding --test translate` · `node e2e/intel.mjs …` (step `translate_selection`) · `node e2e/layout.mjs …` (part `translate_card`)

## #ai-outline AI outline and Quick Read (C12, P1.M7.UND.4–5, UI.3)
tags: ai outline, extended contents, bullets per section, kept outline, quick read, chat mode, question, answers, approach, considerations, quotes
connects: #matrix #methods-card #chat
practice: command panel
- `knowledge.outline` and `knowledge.quick_read` (`engines/knowledge/facade/src/reading.rs`; knowledge contract 0.11.0). In the Knowledge engine (not Understanding, as the M7 table names it) because the paper's passages, their sections and the search live there.
- Outline: the paper's passages by section, back matter left out, at most 7 key sections; per section the model gives up to 4 bullets, each naming its passage and a quote; a bullet whose quote does not stand in that passage is dropped. Kept by paper file until *Make again* (made on request, not during background preparation).
- Quick Read: the passages found for the question; overview, Answers (with details), Approach, Considerations, each point with a checked quote; *The paper does not address this* when nothing is found or no answer stands.
- UI: Contents panel *Sections / AI outline* switch (a wide kit `Segmented`), the choice kept (`ui/reader/src/intel/AiOutline.tsx`); the outline is kept with the paper (`workspace.save_outline`, `outlines/<paper id>.json` with the file hash) and shown again at once (`knowledge.kept_outline`). Quick Read is the third chat mode (`ChatMode::QuickRead`, `quick_turn` in `reading.rs`): one paper, its points cited `[n]`; several papers are answered as Understanding. A click on a point goes to the passage and flashes it.
- best: key sections leave out back matter and keep reading order — `test:key_sections_leave_out_back_matter_and_keep_reading_order`
- best: points stand only on their own passage — `test:points_stand_only_on_their_own_passage`
- best: outline and quick read rest on quotes; the outline is kept with the paper and given back unmade; Quick read in the chat is a cited turn — `test:outline_and_quick_read_rest_on_quotes`
- best: a Quick read becomes a chat answer whose points cite their quotes — `test:quick_read_becomes_an_answer_with_its_quotes_as_cites`
check: `cargo test -p ep-knowledge --lib reading` · `cargo test -p ep-knowledge --test reading` · `node --test ui/reader/tests/reading.test.mjs` · `node e2e/intel.mjs …` (steps `outline_and_quick_read_quote_the_paper`, `ai_outline_panel`) · `node e2e/chat.mjs …` (step `quick_read_is_a_chat_mode`) · `node e2e/layout.mjs …` (part `ai_outline`)

## #add-to-project Add papers to a project (C12, P1.M7.BRG.1)
tags: add to project, copy papers, another library, project folder, tags, add to collection
connects: #library-files
practice: engine
- `workspace.add_to_project` (`engines/workspace/facade/src/projects.rs`; workspace contract 0.13.0): the other folder is opened on its own, the papers are copied with title, authors, DOI and tags (and the tags given), details set there are kept; the open library stays open and is refused as a target. *Add to collection* is the library's *Move to* folder menu.
- UI: *Add to project* for the papers chosen (`ui/reader/src/shell/ProjectSheet.tsx`).
- best: papers go to another project with their tags — `test:papers_go_to_another_project_with_their_tags`
check: `cargo test -p ep-workspace --test projects` · `node e2e/layout.mjs …` (part `project_sheet`)

## #highlights-view All highlights in one place (C12, P1.M7.UI.4)
tags: highlights, comments, annotations library, filter by colour, category, search highlights
connects: #notes-export
practice: panel
- `ui/reader/src/shell/HighlightsView.tsx` (library nav *Highlights*: every paper's `document.annotations`, filter by paper, colour, category, words; a click opens the paper at the passage), filter in `ui/reader/src/shell/highlights.ts`.
- best: highlights are filtered by paper, colour, category and words, in reading order — `test:highlights are filtered by paper, colour, category and words, in reading order`
check: `node --test ui/reader/tests/highlights.test.mjs` · `node e2e/library.mjs …` (step `all_highlights_in_one_place`) · `node e2e/layout.mjs …` (part `highlights_view`)

## #notes-export Notes to write with, and a PDF copy (C12, P1.M7.PUB.1–2)
tags: export notes, markdown, typst, pandoc, citations, page numbers, bib, save a copy, annotated pdf
connects: #library-files
practice: engine
- `publishing.export_notes` (`engines/publishing/facade/src/notes.rs`, text in `engines/publishing/core/src/notes.rs`; publishing contract 0.3.0): highlights by page and notes, Markdown with `[@key, p. N]` or Typst with `@key[p. N]` and `#bibliography`, and the paper's BibTeX.
- A copy of the PDF with its annotations: host command `save_paper_copy` (`.pdf` only); unsaved annotations are saved into the paper first, as Save into PDF does.
- UI: the paper's menu (*Save a copy with annotations…*, *Export notes as Markdown…*, *Export notes as Typst…*), `ui/reader/src/shell/paper-files.ts`.
- best: markdown notes cite their pages — `test:markdown_notes_cite_their_pages`
- best: typst notes cite their pages and escape text — `test:typst_notes_cite_their_pages_and_escape_text`
check: `cargo test -p ep-publishing-core notes` · `cargo test -p ep-publishing --test library` (export_notes on a real PDF) · `node --test ui/reader/tests/file-names.test.mjs`

## #glossary Glossary of a paper (C12, P1.M7.UND.2)
tags: glossary, abbreviations, acronyms, defined terms, symbols, nomenclature, definitions
connects: #methods-card #hover
practice: engine
- Code only: `engines/understanding/core/src/glossary.rs` (abbreviations by `abbreviations::defined`, "X is defined as", "we define X as"), `engines/understanding/facade/src/glossary.rs` (`understanding.glossary`, with the paper's symbols from `math_words`; understanding contract 0.8.0).
- UI: the *Glossary* part of the Summary sheet (`ui/reader/src/shell/SummarySheet.tsx`), each entry with its page.
- best: abbreviations stand for the paper's own words — `test:abbreviations_stand_for_the_paper_s_own_words`
- best: the glossary is the paper's own words where it defines them — `test:the_glossary_is_the_paper_s_own_words_where_it_defines_them`
check: `cargo test -p ep-understanding-core glossary` · `cargo test -p ep-understanding --test glossary` · `node e2e/intel.mjs …` (step `glossary_is_the_paper_s_words`)

## #linux Linux (C11)
tags: linux, unix, xdg, process group, killpg, setpgid, AppImage, deb, self-test, xvfb, ctrl cmd, natives
connects: #library-files
practice: engine
- `foundation/os-unix`: XDG folders (`XdgDirs`), children in their own process group, ended with the app (`GroupSpawner`: `process_group`, `PR_SET_PDEATHSIG`, `killpg`), `xdg-open`/`lp` (`XdgShell`), battery from `/sys/class/power_supply` (`UnixMachine`). The hosts use them on Unix.
- Installed files: `ep_config::installed_dirs` (beside the executable, or `../lib/<product>` where `.deb`/AppImage bundles put them); PDFium, ONNX Runtime, llama.cpp and the bundled models are looked for there.
- Bundles: `hosts/reader/src-tauri/tauri.linux.conf.json` (`.deb`, `.AppImage`, PNG icons, Linux libraries). Natives: `natives.toml` entries per `os`; `fetch-natives` takes only this system's, and unpacks zips with `unzip` on Linux.
- `--self-test <pdf>` (`hosts/reader/src-tauri/src/self_test.rs`): engines only, add and prepare a paper, exit 0/1. CI job `linux` runs it under `xvfb-run`.
- One place maps Ctrl/Cmd: `primary(e)` in `ui/kit/src/keymap.ts`.
- best: folders follow the XDG rules — `test:folders_follow_the_xdg_rules`
- best: stopping a child stops what it started — `test:stopping_a_child_stops_what_it_started`
- best: an installed app's files are beside it or in its lib folder — `test:an_installed_app_s_files_are_beside_it_or_in_its_lib_folder`
check: `cargo test -p ep-os-unix` (process groups on Linux only) · `cargo clippy -p ep-os-unix --target x86_64-unknown-linux-gnu` · `electropaper-reader --self-test fixtures/documents/product-manual.pdf` with `EP_DATA_DIR` set
- Not yet: PDFium and llama.cpp for Linux are listed but not pinned (their hashes need the archives); the secret store on Linux (keys of model servers) is not wired.

## #library-files The library as files (C10)
tags: export library, files, folder, PDF with annotations, notes Markdown, highlights, bib, BibTeX, Git, your files stay yours
connects: #supplementary #matrix
practice: engine
- Engine: `engines/publishing/facade/src/library.rs` (`publishing.export_library`: unsaved annotations saved into the paper's PDF first, as Save into PDF does; then the PDFs, notes, marks and `.bib` written under names from BibTeX keys), the text files in `engines/publishing/core/src/library.rs` (publishing contract 0.2.0). The host gives the engine the stored files' paths (`Publishing::use_files`).
- UI: *Export the library as files…* in the library tools, *Export as files* for the papers chosen (`ui/reader/src/shell/LibraryView.tsx`).
- best: the library as files comes back whole — `test:the_library_as_files_comes_back_whole`
- best: place links in notes open the exported PDF — `test:place_links_in_notes_open_the_exported_pdf`
check: `cargo test -p ep-publishing --test library` · `cargo test -p ep-publishing-core library` · `node e2e/library.mjs …` (step `library_as_files`)

## #matrix Cross-paper matrix (C9)
tags: matrix, compare papers, datasets, metrics, baselines, hyperparameters, PICO, population, intervention, outcome, not stated
connects: #methods-card #tables-exact
practice: engine
- Engine: `engines/knowledge/facade/src/matrix.rs` (`knowledge.matrix_cell`, task `matrix.cell`: that paper's nearest passages only; kept only with a quote that stands in the passage it names, else *Not stated*), contract `engines/knowledge/contract/src/matrix.rs` (knowledge contract 0.10.0).
- UI: `ui/reader/src/shell/MatrixSheet.tsx` (from the library selection: *Compare in a matrix*; columns, your own question, fill one cell at a time, stop, copy Markdown, save CSV), `intel/matrix.ts` (the table to export).
- best: cells come from their paper with quotes that stand — `test:cells_come_from_their_paper_with_quotes_that_stand`
- best: the matrix exports as CSV and Markdown, with Not stated and pages — `test:the matrix exports as CSV and Markdown, with Not stated and pages`
check: `cargo test -p ep-knowledge --test matrix` · `node --test ui/reader/tests/matrix.test.mjs` · `node e2e/find.mjs …` with `EP_LLM_DIR` (step `matrix_cells_rest_on_quotes`)

## #methods-card Methods and statistics card (C8)
tags: methods, statistics, sample size, study design, software version, reference genome, hardware, statistical model, multiple comparisons, FDR, Bonferroni
connects: #supplementary
practice: engine
- Code first: `engines/understanding/core/src/methods.rs` (patterns, the sentence each value stands in, `stands_in`, `place_of`). The model only for the empty fields, its lines kept only when the quote stands in the paper: `engines/understanding/facade/src/methods.rs` (`understanding.methods`, task `methods.card`; understanding contract 0.7.0).
- UI: the *Methods and statistics* part of the Summary sheet (`ui/reader/src/shell/SummarySheet.tsx`), each line with its quote and page.
- best: every line of a methods section — `test:every_line_of_a_methods_section`
- best: every line has a quote from the paper — `test:every_line_has_a_quote_from_the_paper`
check: `cargo test -p ep-understanding-core methods` · `cargo test -p ep-understanding --test methods` · `node e2e/intel.mjs …` (step `methods_quotes_stand`)

## #supplementary Supplementary files of a paper (C7)
tags: supplementary, SI, supporting information, attach, attachment, csv, tsv, sheet, grid, Table S2, Supplementary Data
connects: #tables-exact #hover
practice: engine
- Engine: `engines/workspace/facade/src/attachments.rs` (`workspace.attach`, `attachments`, `detach`; an SI PDF is stored as a paper of the library, sheets as they are; migration 10), contract `engines/workspace/contract/src/attachments.rs` (workspace contract 0.12.0, *Supplementary files*).
- UI: `ui/reader/src/intel/attachments.ts` (state, *Attach supplementary files…*), `intel/SheetView.tsx` (virtualised grid beside the paper: search, a filter per column, sort), `intel/sheet.ts` (CSV/TSV reading, the view, which file a mention names, labels in an SI PDF); the library lists files under their paper (`shell/LibraryView.tsx`); a "Table S2" mention offers *Open in …* (`intel/MentionPeek.tsx`), an SI PDF opening at that label (`App.tsx` `supplements.open`).
- Not yet: XLSX (needs the `calamine` crate, a download to approve).
- best: attach, list and take off supplementary files — `test:attach_list_and_take_off_supplementary_files`
- best: a mention names an attached sheet, or a label in the SI PDF — `test:a mention names an attached sheet, or a label in the SI PDF`
- best: 200 000 rows are filtered and sorted quickly — `test:200 000 rows are filtered and sorted quickly`
check: `cargo test -p ep-workspace --test attachments` · `node --test ui/reader/tests/sheet.test.mjs` · `node e2e/library.mjs …` (step `supplementary_sheet`)

## #tables-exact Tables exactly, and their exports (C6)
tags: table, regression table, standard error, significance stars, merged header, multi-row header, notes under table, export, csv, tsv, markdown, latex, booktabs, pandas
connects: #hover
practice: engine
- Engine: `engines/document/core/src/intel/tables.rs` (merged header cells by the columns their words lie over, notes in the box and just under it, every cell checked against the page's text) and `intel/regression.rs` (stars, a coefficient with its error in one cell, model numbers as a header, kinds of rows); contract `Cell.span/stars/found`, `Table.kinds/notes/regression` (document contract 0.6.0, *Tables*).
- Table answers: `engines/understanding/facade/src/tables.rs` `grid` — error rows are not entries; a merged heading names its columns.
- UI: `ui/reader/src/intel/TableView.tsx` (merged headings, errors stay under their coefficient when sorting, notes, marked cells; *Copy as* / *Save as*), `intel/table-export.ts` (CSV, TSV, Markdown, LaTeX booktabs, pandas).
- best: a regression table with errors below and a note — `test:a_regression_table_with_errors_below_and_a_note`
- best: a regression table with errors in the same cell and notes under it — `test:a_regression_table_with_errors_in_the_same_cell_and_notes_under_it`
- best: a header over column groups is one merged cell each — `test:a_header_over_column_groups_is_one_merged_cell_each`
- best: LaTeX uses booktabs, a multicolumn header and escapes — `test:LaTeX uses booktabs, a multicolumn header and escapes`
check: `cargo test -p ep-document-core tables` · `cargo test -p ep-understanding tables` · `node --test ui/reader/tests/table-export.test.mjs` · `node e2e/intel.mjs …` (step `table_exports`)

## #hover Hover previews, symbols included (C5)
tags: hover, preview, symbol, nomenclature, where x is, glossary of symbols, popover delay
connects: #pins
practice: dialog
- Every preview on the page opens after 300 ms (`HOVER_MS` in `ui/reader/src/intel/symbol-hover.ts`): figures, tables, equations, theorems, sections and appendices, `[n]` and author–year markers (`intel/PageLinks.tsx`).
- Symbols: a word of the text layer that is a symbol the paper defines ("where ρ is the density", a Nomenclature list; from `understanding.math_words`, found by code) opens a card with its meaning word for word, *Go to page* and *Pin* (`viewer/Page.tsx` `TextLayer`, `intel/Peek.tsx` `SymbolPeek`, `symbolsOf` in `intel/state.ts`).
- best: a word of the page finds the symbol the paper defines — `test:a word of the page finds the symbol the paper defines`
- best: plain words are not symbols, even when one is defined like that — `test:plain words are not symbols, even when one is defined like that`
check: `node --test ui/reader/tests/symbol-hover.test.mjs` · `node e2e/intel.mjs …` (step `symbol_hover_card`)

## #pins Pin and split (C4)
tags: pin, pinned, pin pane, pin window, side by side, split, two places, same paper twice, zoom pinned figure, pins across papers, glass, blur, minimize pins, floating, sticky note, move, resize, scroll bars, go to pinned
connects: #servers
practice: dialog
- `ui/reader/src/intel/pins.ts` (one list for every paper, kept in `localStorage` `ep.pins`, each pin with its paper; pure list logic and `drawWidth`; minimized state `ep.pins.hidden`), `intel/PinPane.tsx` (glass window over the focused pane, moved by its head and resized from any edge — `placed`/`dragged` in `pins.ts` keep it clear of the scroll bars, kept in `ep.pins.box`; fold, ×; it unfolds from and minimizes into the *Pinned* button in the top bar, `togglePins` in `App.tsx`; a click on a picture or text goes to its place through `openPlace` in `shell/frame.ts`, which opens the paper when closed; pictures drawn again at the pane's width × zoom × screen ratio), *Pin* on the figure/table/equation/region card and the citation card (`intel/Peek.tsx`).
- Split: `shell/session.ts` — *Split view* (Ctrl+\\) always opens the paper being read beside it with its own scroll, annotations shared; a tab's right-click menu in `App.tsx` has *Show in the other pane too* (`showInOther`) and *Move to the other pane*; joined, a paper in both is one tab (`toggleSplit`); command *Show this paper side by side* (`splitSame`).
- best: the same thing pinned twice is one pin; pins fold and close one by one — `test:the same thing pinned twice is one pin`
- best: pins belong to the reader, not a paper — kept and read back, each with its paper — `test:pins are kept for every paper and read back`
- best: the pin window stays clear of the scroll bars, moves by its head and resizes from any edge — `test:the pin window stays clear of the scroll bars, moves by its head and resizes from any edge` · `test:pin_window_moves_resizes_and_clears_scroll_bars`
- best: a pin pinned in one paper is seen in another, goes back to its place on a click, and folds into its top bar button — `test:pin_seen_in_another_paper` `test:pin_click_goes_to_its_place` `test:pins_fold_into_the_top_bar_button`
- best: a pinned picture is drawn again, sharper, when the pane is zoomed — `test:a pinned picture is drawn again, sharper, when the pane is zoomed`
- best: one paper split shows it twice, each in its own tab; joined it is one tab — `test:one paper split shows it twice, each in its own tab`
- best: split with several papers open shows the one being read in both panes, and a tab opens in the other pane too — `test:split with several papers open shows the one being read in both panes`
- best: a highlight made in one view of a split paper is in the other — `test:split_one_paper_works_in_both`
check: `node --test ui/reader/tests/pins.test.mjs ui/reader/tests/session.test.mjs` · `node e2e/intel.mjs …` (steps `pin_stays_while_scrolling`, `unpin`, `split_one_paper`) · `e2e/layout.mjs` part `pin_pane`

## #servers Where models run, servers and the air-gap (C3)
tags: api, server, openai, openrouter, anthropic, ollama, vllm, lm studio, model per task, kinds of work, key, credential manager, hybrid, api only, local only, routes, air-gap, air-gapped, offline, keep offline, sensitivity
connects: #library #folders #cite
practice: command engine dialog
- Adapter `engines/inference/adapters/remote` (`ep-inference-remote`): OpenAI-style chat completions and Anthropic's Messages API, streamed; model lists (`/v1/models`, Ollama `/api/tags`); plain HTTP only to this computer. Facade `engines/inference/facade/src/servers.rs`: `add_server`, `remove_server`, `server_models`, `set_server_models`, the router (`served`): `choose { runs, routes }`; keys in the key store as `server:<id>` (host: Windows Credential Manager; `EP_KEYSTORE=memory` in tests).
- Air-gap: Workspace `set_air_gap`/`air_gap` (papers and folders, migration 9); Knowledge `NetworkSetting.air_gapped` and `knowledge.sensitivity`; each Knowledge and Understanding command that sends paper text marks its call (`sensitivity.rs`), unmarked calls stay `local_only`.
- Reader: Settings → Language model → `ui/reader/src/shell/WhereModelsRun.tsx` (switch, air-gap, servers, routing table; `where-models.ts`); *Keep offline* in paper and folder menus; status line *Answered by …*, *Offline: this paper*, *Air-gapped*.
- Kinds of work (route keys) come from task names in `kind_of` (`servers.rs`): chat, reading (AI outline, Quick read, matrix, methods, tables), explain, digest, links, notes, sorting, translate. *Add a server* takes model names and the kinds each does (`ModelRow`, `routesFromRows`, `tickKind` in `where-models.ts`); adding offers them and routes them, *Local only* becomes *Hybrid*.
- Not yet: the *Get a model* catalog and downloads (needs a checked catalog of files and hashes), Ollama *Pull*, *Search Hugging Face*.
- best: local-only text never reaches a server, whatever the switch says — `test:the_switch_and_routes_decide_where_work_runs`
- best: a chat about a paper or folder kept offline, or with the app air-gapped, is answered here and nothing goes to the web — `test:papers_and_folders_kept_offline_are_answered_here`
- best: the adapter speaks both formats against recorded answers, keys sent the right way — `test:an_openai_style_server_answers_in_pieces` · `test:anthropic_answers_in_pieces_and_continues_a_prefill` · `test:model_lists_and_a_wrong_key`
- best: a folder keeps the papers in it and in its folders offline — `test:folders_and_papers_kept_offline`
- best: routes follow the switch; a route equal to the default is not kept — `test:each kind of work goes where the switch and its route say`
- best: every task name has a kind Settings shows — `test:kinds_of_work`
- best: models named when a server is added do the work ticked for them, one model per kind — `test:models named when a server is added get the kinds of work ticked for them` · `test:a kind of work ticked in one row leaves the others`
check: `cargo test -p ep-inference-remote -p ep-inference --test servers -p ep-knowledge --test airgap -p ep-workspace --test airgap` · `node e2e/library.mjs <reader.exe> <scratch> <out>` (steps `server_models_and_their_work`, `where_models_run`, `keep_offline`)

## #zotero Import from Zotero, read only (C2)
tags: zotero, import, better bibtex, citekey, citation key, collections, sync, local api
connects: #library #folders #cite
practice: command engine dialog
- Adapter `engines/workspace/adapters/zotero`: the running Zotero 7's local API (`api.rs`, a localhost-only client in `http.rs`) or a copy of `zotero.sqlite` (`sqlite.rs`); Better BibTeX keys from its JSON-RPC or a copy of `better-bibtex.sqlite`. Facade `engines/workspace/facade/src/zotero.rs`: `workspace.zotero_status`, `zotero_library`, `zotero_import` (migration 8: `paper.external`).
- Reader: Library → the library icon (*Import from Zotero…*) opens `ui/reader/src/shell/ZoteroSheet.tsx`; *Copy citation key* in a paper's menu. Sample data: `fixtures/zotero/*.sql`. Test hooks: `EP_ZOTERO_DIR`, `EP_ZOTERO_PORT`.
- PDFs are copied (never used in place): the library keeps papers by content and saves annotations as new versions, so Zotero's files are never written.
- best: Zotero is only read — the live database is copied, the copy opened read only and deleted — `test:a_copy_of_zotero_sqlite_gives_the_personal_library`
- best: the local API's recorded answers give the same library as the database — `test:the_local_api_gives_the_same_library`
- best: importing again brings Zotero's changes in without adding papers twice or overwriting what the person set — `test:a_zotero_collection_is_imported_then_brought_up_to_date`
- best: collections are shown as a tree — `test:Zotero collections are shown as a tree, parents first and names in order`
check: `cargo test -p ep-workspace-zotero -p ep-workspace --test zotero` · `node e2e/library.mjs <reader.exe> <scratch> <out>` (step `zotero_import`)

## #folders Folders, selecting several papers, suggested sorting
tags: folder, collection, sort, organise, select, multi, move, drag, remove several, undo, suggest
connects: #library #inference #explain #layout #knowledge
practice: page panel command data ai
- Folders are collections with a parent (migration 7): `engines/workspace/facade/src/folders.rs`; every change of several papers is one transaction and has its undo.
- Suggesting: `engines/understanding/facade/src/sorting.rs`; only names from its own list can be answered, so nothing is lost or doubled. Applying needs the person's approval: `ui/reader/src/shell/SortSheet.tsx`.
- Page: `ui/reader/src/shell/LibraryView.tsx`, `ui/reader/src/shell/LibraryFolders.tsx`. Dragging is made with pointer events (the window's own file drop turns HTML dragging off).
- best: all of it or nothing, and back again — `test:a_sorting_is_applied_whole_or_not_at_all` `test:several_papers_move_at_once_and_back`
- best: no paper is lost when a folder goes — `test:deleting_a_folder_keeps_its_papers`
- best: a suggestion changes nothing until it is approved — `test:suggestion_changes_nothing_until_approved`
- best: every paper is in exactly one place — `test:every_paper_is_in_exactly_one_place`
- best: any number of papers fits one question; a part that fails does not lose the others — `test:many_papers_fit_into_one_question` `test:a_part_that_cannot_be_read_does_not_lose_the_others` `test:all_papers_of_a_library_are_sorted`
- best: what a model names is cleaned before it is used — `test:folder_names_are_clean_and_not_doubled`
check: `cargo test -p ep-workspace -p ep-understanding` · `node e2e/folders.mjs <reader.exe> <scratch> <out>`

## #knowledge Asking the library, summaries of papers
tags: understood, brain, background, automatic, resume, ask, question, search library, summary, digest, section, tags, related papers, nearest, figure, npv, topics
connects: #library #folders #inference #search #labels #layout
practice: page dialog longwork ai command engine data
- Contract `engines/knowledge/CONTRACT.md`. Cutting a paper into sections, checks and ranking are pure (`engines/knowledge/core/src/split.rs`, `check.rs`, `rank.rs` beside it); making summaries `engines/knowledge/facade/src/digest.rs`; asking `engines/knowledge/facade/src/find.rs`.
- It uses other engines over the bus: text, outline, captions, search and pictures from Document; storage from Workspace (`workspace.save_digest`, `engines/workspace/facade/src/digests.rs`); answers from Inference (tasks `digest` and `find`, `background` for summaries).
- A question becomes 1–4 **things**, each with its other names; a place counts by how many things are named there, not by how many words. That, and the model's grade, order the places.
- Page: `ui/reader/src/shell/AskView.tsx`, `ui/reader/src/shell/SummarySheet.tsx`; state outside the view: `ui/reader/src/assistant/ask.ts`.
- best: a number in a summary stands in its section — `test:summaries_are_checked_against_their_section` `test:wrong_numbers_are_seen_and_dropped`
- best: what the section does not carry is replaced by its own words — `test:a_made_up_summary_is_not_grounded`
- best: what the words find is shown before any model answers — `test:words_find_at_once` `test:results_appear_at_once_and_grow`
- best: things put together are taken apart; abbreviations are written out as the papers do — `test:things_put_together_are_taken_apart` `test:abbreviations_are_written_out_as_the_papers_do`
- best: a summary is kept with its paper and goes with it — `test:a_digest_is_kept_with_its_paper_and_goes_with_it`
- best: background work waits for people — `test:what_a_person_asks_goes_before_background_answers`
- best: long work can be read while it grows, stopped and gone on with — `test:papers_asked_for_come_next_and_only_they_are_written` `test:the_library_is_digested_in_the_background_and_can_be_stopped` `test:a_summary_grows_while_it_is_made`
- best: running heads and feet are no text — `test:running_heads_and_feet_are_left_out`
- best: papers are understood by themselves, once, and gone on with after an early end — `test:every_paper_is_understood_by_itself_and_nothing_is_made_twice` `test:a_paper_closed_too_early_is_gone_on_with_the_next_time`
- best: out of the way: people, reading and the battery come first — `test:a_person_comes_first` `test:reading_stays_fluid` `test:on_battery_only_what_a_person_asks_is_made`
- Marks and start: `ui/reader/src/shell/BrainMark.tsx`, `ui/reader/src/assistant/understand.ts`
check: `cargo test -p ep-knowledge-core -p ep-knowledge -p ep-workspace` · `node e2e/find.mjs <reader.exe> <scratch> <out>` · `node e2e/understand.mjs <reader.exe> <scratch> <out>`

## #passages Passages, the index, locating quotes (M6)
tags: passage, chunk, chunking, index, tantivy, bm25, vector, embedding, hybrid, fusion, rrf, rerank, locate, quote, quads, hyphenation, recall, golden chat
connects: #knowledge #search #text #selection
practice: command engine data
- Contract `engines/knowledge/CONTRACT.md` (*Passages*, *Indexes*, *Locating*), ADR-008. Pure: `engines/knowledge/core/src/passage.rs` (sentences → ~700-character passages, kinds), `locate.rs` (quote → characters → quads), `index.rs` (ports, exact f16 vectors), `fuse.rs` (reciprocal-rank fusion, re-rank, notation folding). Word index: `engines/knowledge/adapters/tantivy`. Store and commands: `engines/knowledge/facade/src/passages.rs`.
- The index is derived data under `index/` of the library folder (`text/`, `passages/<paper>.json`, `vectors/<model>/`), made after the quick digests and on the spot for a chat's papers; tantivy's writer lives only while writing, so two engines on one folder do not lock each other out.
- Vectors only with an embedder (`Knowledge::use_embedder`); without one, search is by words and says `used_vectors: false`. Nothing is downloaded by itself.
- Golden chat set: `fixtures/golden/chat/questions.toml` (P0.C.3).
- best: evidence is positional: a passage that cannot be placed on its page is not indexed — `test:every_passage_is_located_and_snapshotted`
- best: quotes are matched by their letters and digits only, so ligatures, line-end hyphens and quotes do not matter — `test:hyphenation_ligatures_and_quotes_do_not_matter` `test:a_quote_changed_by_a_line_break_or_a_word_is_still_found`
- best: a quote's quads follow its line in either direction — `test:a_right_to_left_quote_is_one_quad_per_line`
- best: words and meaning are fused, then a short list re-ranked by code — `test:what_both_lists_find_comes_first` `test:with_an_embedder_meaning_is_searched_too_and_the_index_is_kept`
- best: the budget is measured, not assumed (100k passages, < 50 ms) — `test:search_over_100k_passages_is_within_budget`
- best: retrieval is measured on the golden set (recall@10, every passage located) — `test:golden_passages_are_located_and_found`
check: `cargo test -p ep-knowledge-core -p ep-knowledge-adapter-tantivy -p ep-knowledge --test passages --test golden_chat` · `cargo test -p ep-knowledge-adapter-tantivy --release --test budget -- --ignored --nocapture`

## #chat Chatting with papers (M6)
tags: chat, paper chat, pdf chat, composer, send key, ctrl+enter, web search, wikipedia, web cites, markdown answer, outside sources, outside the paper, ask the paper, several papers, collection, cite, citation, evidence, find_in_paper, tool, cannot answer, does not say, history, stop, golden chat
connects: #passages #knowledge #inference #search #explain
practice: command engine ai page
- Contract `engines/knowledge/CONTRACT.md` (*Chatting with papers*). Pure: `engines/knowledge/core/src/chat.rs` (exact terms of a question, numbered evidence, cites, number checks). Steps: `engines/knowledge/facade/src/chat.rs`. Kept by Workspace as `chats/<id>.json` (`workspace.save_chat`).
- A question is planned by rules first (`engines/knowledge/core/src/plan.rs`: the paper as a whole, the sections it names, searches in the paper's words); the sections are read by role in reading order, then code searches (passages and exact words). The model then says whether the passages are enough and, if not, what to search, find exactly or read (task `chat.step`, at most 3 rounds), and writes the answer streamed (task `chat.answer`, `[n]` cites). Nothing found → "The paper does not say." without asking a model.
- best: "What is the goal of this paper?" reads the paper's opening and its words for an aim, not "goal" and "paper" — `test:the_goal_of_a_paper_reads_its_opening_and_searches_its_words` `test:the_goal_of_a_paper_is_read_from_its_opening_and_not_searched_on_the_web`
- best: section words name the sections read; a fact question keeps its words — `test:section_words_name_the_sections_to_read` `test:a_fact_question_keeps_its_words_and_a_concept_may_go_to_the_web`
- best: the model says what is missing and the sections it asks for are read — `test:the_model_reads_the_sections_it_asks_for_before_it_answers`
- best: only an answer that is a refusal refuses — `test:only_an_answer_that_is_a_refusal_refuses`
- best: a paper whose bookmarks are only Abstract and Acknowledgments is split by its printed headings ("1 | INTRODUCTION") — `test:a_paper_with_two_bookmarks_is_split_by_its_printed_headings` `test:numbers_with_a_bar_are_headings`
- Measured with Qwen3-4B on the golden chat set (64 questions, 2026-12-13): cites the page 0.94, expected words 0.94, unanswerable 9/9, mean ≈ 13 s an answer (`--ignored` test).
- best: passages get vectors from the embedding model of Inference; its failure leaves search by words — `test:the_embedding_model_of_inference_gives_vectors_and_its_failure_leaves_words` `test:golden_recall_by_words_and_by_meaning`
- best: a closing "The paper does not say." after a real answer is dropped — `test:a_refusal_added_after_an_answer_is_dropped`
- best: an answer cites only what it was shown; a sentence with a number its passage lacks is taken out — `test:an_answer_cites_what_it_was_shown_and_wrong_numbers_are_taken_out` `test:a_number_not_in_its_passage_is_taken_out`
- best: symbols and abbreviations are looked for exactly, and the model may look again — `test:symbols_abbreviations_and_quotes_are_looked_for_exactly` `test:the_model_can_look_for_exact_words_before_it_answers`
- best: what the papers do not say is said, never filled in — `test:what_the_papers_do_not_say_is_said_and_never_filled_in` `test:golden_answers_with_the_real_model`
- best: chats are kept with the library, go on with their history, keep their scope — `test:chats_are_kept_go_on_with_their_history_and_can_be_renamed_and_removed` `test:chats_and_references_are_kept_with_the_library`
- best: without a model, the passages found are still given, marked unsupported — `test:without_a_model_the_passages_found_are_given_as_unsupported`
- best: an answer is seen while it is made — `test:an_answer_is_seen_while_it_is_made`
- Reader: the Assistant tab of the right panel (`ui/reader/src/assistant/ChatPanel.tsx`, state in `chat.ts`, design §17.14): scope menu (this paper, open papers, library), kept chats, streamed answer with Stop, `[n]` chips that open the page and mark the passage (`openCite` in `App.tsx`).
- best: a cite opens its page with the passage marked — `test:a_chip_marks_its_passage` `test:answer_cites_page_2`
- best: Stop keeps what was said, marked stopped — `test:stop_keeps_the_answer_as_stopped`
- best: when the papers cannot answer, outside sources are asked only when allowed and asked for, and the answer is labelled — `test:the_paper_cannot_answer_then_outside_sources_are_asked_only_when_allowed` `test:cannot_answer_then_outside_sources_labelled` (fall-back in `outside` of `engines/knowledge/facade/src/chat.rs`; recorded reply `fixtures/replay/scholar/openalex-search-quantum.json`)
- Composer (design §17.18): one card — `+` (what to ask about), the pill of toggles (Web), the model's name, the round Send/Stop; keys follow Settings → Assistant → Send with (`sendKey`, `sends` in `ui/kit/src/settings.ts`).
- best: Ctrl+Enter adds a line and Enter sends, swapped by the setting; the box grows — `test:composer_ctrl_enter_new_line_enter_sends` `test:send_key_follows_the_setting`
- Web (`ChatRequest.web`): Wikipedia, OpenAlex and Semantic Scholar beside the passages, numbered after them, cited as `WebSource` in the web colour (`web_texts` in `engines/knowledge/facade/src/chat.rs`; Wikipedia in `engines/knowledge/adapters/scholar/src/sources.rs` and `parse.rs`; recorded replies `fixtures/replay/scholar/*-pinn.json`).
- best: the web is asked only with Web on and the network allowed, numbered after the passages and cited apart — `test:web_texts_are_numbered_after_the_passages_and_cited_apart` `test:wikipedia_gives_the_introduction_of_the_pages_found_in_search_order` `test:web_toggle_allows_the_network_and_turns_off` `test:web_answer_formatted_and_cites_the_web_apart`
- best: a Markdown answer keeps its shape when checked, and what cites nothing is counted and marked — `test:a_markdown_answer_keeps_its_shape_and_counts_what_cites_nothing` `test:a_table_row_with_a_number_from_nowhere_is_taken_out` `test:cites are read in every form, and what states something without one is found`
- Facts | Understanding (`ChatRequest.mode`, Knowledge contract *Chatting* 8, design §17.19): Understanding gives the model the stored digest — the paper's and its sections' summaries — before the passages, and does not refuse before the model; the segmented choice sits in the composer apart from Web.
- best: what the paper never words as asked is answered from its understanding, labelled, and Facts still refuses — `test:understanding_answers_from_the_paper_as_a_whole` `test:understanding_answers_what_was_the_goal`
- best: the choice is apart from Web and kept — `test:answer_mode_switch_apart_from_web_and_kept`
- Model button (design §17.19): *Model* with a dot — green on the graphics card, amber on the processor, half and half partly, blinking while it loads; a click lists the models (the one picked goes first) and opens Language model settings; Web is its globe alone in a narrow composer.
- best: the model button says where the model runs and lists the models — `test:model_button_shows_where_it_runs_and_lists_models`
check: `cargo test -p ep-knowledge --test chat --test golden_chat --test outside --test web` · `EP_LLM_DIR=… cargo test -p ep-knowledge --test golden_chat -- --ignored --nocapture` · `node e2e/chat.mjs <reader.exe> <scratch> <out>`

## #references References and scholarly sources (M6)
tags: references, bibliography, citation card, cite, doi, arxiv, openalex, semantic scholar, crossref, europe pmc, scholar, citing papers, related papers, open access, free copy, network, network log, replay
connects: #knowledge #objects #models
practice: command engine data page
- Contract `engines/knowledge/CONTRACT.md` (*References*). Sources: `engines/knowledge/adapters/scholar` (`parse.rs` reads each source into one `Work`, `client.rs` the one client — rate limits, 7-day cache under `index/scholar/`, retries, log — `sources.rs` what is asked in which order, `http.rs` HTTPS with rustls). Engine: `engines/knowledge/facade/src/references.rs`. Kept with the paper as `references/<paper>.json` (`workspace.save_references`).
- Off until the person allows it (`knowledge.set_network`, kept as `knowledge.json` in the app's config folder); network commands use the `scholarly` permission and the engine answers `network_off` until allowed.
- Recorded replies: `fixtures/replay/scholar/` (hand-made in each source's shape; `EP_SCHOLAR_REPLAY` makes the app use them).
- Reader: citation card in `ui/reader/src/intel/Peek.tsx` with `references/WorkView.tsx`; panel `references/ReferencesPanel.tsx` (left panel); Settings → `references/ScholarlySources.tsx`; state `references/state.ts`; design §17.15.
- best: every source is read into one shape, from recorded replies — `test:a_doi_is_read_from_crossref_and_openalex_into_one_work` `test:an_arxiv_id_is_read_from_the_atom_feed` `test:europe_pmc_is_read_with_its_free_copy`
- Measured offline on the 19 fixture papers: 1 345 entries, 11 % with a DOI or arXiv id, 99 % with a title — `test:resolution_rate_on_the_fixture_papers` (`--ignored`).
- best: a found title is taken only when it is the same work — `test:a_title_is_taken_only_when_it_matches`
- best: one client: cache, rate limits, retries, a log of every request — `test:answers_are_cached_and_sources_asked_no_faster_than_they_allow` `test:a_failing_source_is_tried_again_then_given_up`
- best: nothing is asked online until the person allows it — `test:references_are_known_offline_and_looked_up_only_when_allowed` `test:references_listed_offline_and_nothing_asked`
- best: a copy is downloaded only by the person and only when it is open access — `test:a_copy_is_fetched_only_when_it_is_open_access`
- best: every request is visible in Settings — `test:settings_lists_every_request`
check: `cargo test -p ep-knowledge-adapter-scholar` · `cargo test -p ep-knowledge --test references` · `node e2e/references.mjs <reader.exe> <scratch> <out>`

## #cite Citing and reference files (C1)
tags: cite, citation, style, APA, IEEE, Chicago, ACS, Vancouver, Harvard, MLA, BibTeX, RIS, CSL-JSON, EndNote, export
connects: #references #library
practice: command engine dialog
- Engine `engines/publishing` (contract `CONTRACT.md`): `publishing.cite` and `publishing.export`. Hand-written styles in `core/src/styles.rs`, names in `core/src/names.rs`, details read from a printed entry or a PDF subject line in `core/src/details.rs`, files in `core/src/export.rs`.
- Reader: *Cite* in a paper's menu (`ui/reader/src/shell/LibraryView.tsx`) and on every reference card (`ui/reader/src/references/WorkView.tsx`) open `ui/reader/src/references/CiteSheet.tsx`; helpers in `cite.ts`. Files are written by the host's `save_text_file`.
- best: every style and every format has a snapshot (`engines/publishing/core/tests/snapshots/`; `EP_UPDATE_SNAPSHOTS=1` rewrites them) — `test:every_style_matches_its_snapshot` `test:every_format_matches_its_snapshot`
- best: Persian and other non-Latin names and titles are kept as written, never cut into initials — `test:persian_titles_and_names_are_kept_as_written` `test:persian_names_and_organisations_are_kept_whole`
- best: BibTeX keys are `surnameYEARfirstword` and told apart with a letter — `test:keys_are_stable_and_told_apart`
- best: a paper, an entry of its reference list and a matched work are all citable; what is missing is read from the printed entry — `test:a_library_paper_and_a_reference_are_cited_and_exported` `test:details_are_read_from_the_printed_entry`
- best: copied citations keep their italics, and the entry's HTML is read as runs, never as a page — `test:an entry's italics and bold are runs of text, and its escapes are undone`
check: `cargo test -p ep-publishing-core -p ep-publishing` · `pnpm --filter @electropaper/reader-ui test`

## #terms Where a term is used, narrow judges (M6)
tags: term, where is it used, where else, used elsewhere, definition, defined, abbreviation, written-out form, per page, occurrences, judge, judges, yes or no, threshold, labels, agreement
connects: #passages #search #knowledge #inference
practice: command engine ai page
- Contract `engines/knowledge/CONTRACT.md` (*Where a term is used*, *Judges*). Term usage: `engines/knowledge/facade/src/terms.rs` (`forms` adds the abbreviation or written-out form, one `document.search` for all forms, references left out, definitions first). Judges: assets `engines/knowledge/judges/<name>.toml` with hand labels `<name>.labels.toml`, read by `engines/knowledge/facade/src/judges.rs` (grade 0–3 with a schema, task `judge.<name>`).
- Reader: *Where is it used* on the selection bar (`ui/reader/src/annotations/SelectionBar.tsx`, `usageSelection` in `viewer/Viewer.tsx`) opens `ui/reader/src/intel/TermPeek.tsx` (design §17.16).
- best: a term is looked for with its abbreviation, page by page, definitions first — `test:a_term_is_looked_for_with_its_abbreviation` `test:a_term_is_found_with_its_written_out_form_page_by_page` `test:term_usage_lists_every_place`
- best: a judge's grade becomes yes or no at its versioned threshold — `test:a_grade_becomes_yes_or_no_at_the_threshold` `test:every_judge_asset_reads`
- Measured with Qwen3-4B: the judges agree with the hand labels 0.97 (31 of 32).
- best: judges are measured against hand labels with the real model — `test:judges_agree_with_the_labels`
check: `cargo test -p ep-knowledge --test terms --test judges` · `EP_LLM_DIR=… cargo test -p ep-knowledge --test judges -- --ignored --nocapture` · `node e2e/references.mjs <reader.exe> <scratch> <out>`

## #provenance History of a paper: what AI said and what changed (M6)
tags: provenance, history, history panel, steps, branch, branches, marks, back to here, go back, version tree, photoshop history, git-like, memory, forget, delete history, correct, correction, edit memory, what ai said, model, assets, prompts, sources, annotation changes, audit
connects: #chat #explain #annotations #knowledge #library
practice: command engine ai page
- Contracts: `engines/knowledge/CONTRACT.md` (*Provenance*), `engines/workspace/CONTRACT.md` (`workspace.add_provenance` …). Store: `engines/workspace/facade/src/provenance.rs` (`provenance/<id>.json` in the library folder). Recording: `engines/knowledge/facade/src/provenance.rs` (chat turns from `finish` in `chat.rs`; `understanding.explained` and `document.annotations_changed` with `changes`, listened to from `register`).
- Reader: `ui/reader/src/history/HistoryPanel.tsx` (left panel *History*; design `docs/design/history-2026-12-14.md`): *Edits* — the annotation history as steps, oldest first, the state highlighted, undone steps dimmed; a click shows the annotation (`goToPlace`), *Back to here* (`goToStep` in `annotations/state.ts`), marks, other branches (`history/tree.ts`: `lineOf`, `rowsOf`, `branchesAt`). *AI* — what AI said; a question or answer opens its chat (`openChat`, `openAssistant` in `shell/frame.ts`), an explanation or summary its page; corrected, never deleted from the panel (`knowledge.forget` stays for privacy).
- Annotation tree: Document engine `engines/document/facade/src/annotations.rs` (migration 2: `annotation_step`, `annotation_head`, `annotation_left`, `annotation_mark`; `move_to` undoes up to the common ancestor and redoes down); `document.annotations_history`, `annotations_goto`, `annotations_mark` (document contract 0.7.0).
- best: every AI output and annotation change is kept with model, prompts and sources, and can be corrected and deleted — `test:every_ai_output_and_annotation_change_is_kept_and_can_be_corrected_and_deleted`
- best: the store lists newest first, keeps a correction beside the original, deletes only after approval — `test:provenance_is_kept_listed_newest_first_corrected_and_forgotten`
- best: edits are a tree — going back and editing starts a branch, any step can be the state, Undo and Redo follow the branch left, steps can be marked, an older line migrates — `test:history_is_a_tree_with_branches_and_marks` · `test:an_older_history_becomes_a_line`
- best: the line through the state and its branch points, pure — `test:the line runs from the paper as opened through the state to the end of its branch` · `test:rows say what is done, the state and what was undone, and where it branches` · `test:the other branches are listed by their end`
- best: the person sees steps, goes back, branches, marks, and opens what AI said — `test:edits_are_steps_oldest_first` `test:a_step_shows_its_annotation` `test:back_then_on_makes_a_branch_and_nothing_is_lost` `test:a_step_is_marked` `test:ai_entries_apart_corrected_never_deleted` `test:a_question_opens_its_chat`
check: `cargo test -p ep-knowledge --test provenance` · `cargo test -p ep-workspace --test folders` · `cargo test -p ep-document --test annotations` · `node --test ui/reader/tests/history-tree.test.mjs` · `node e2e/history.mjs <reader.exe> <scratch> <out>`

## #inference Language models (M5)
tags: inference, llm, model folder, search models, suggestion, order, first choice, second choice, fallback, memory full, vram, keep ready, slow, gguf, llama.cpp, sidecar, qwen, replay, schema, vulkan, cuda
connects: #explain #bus #natives #models
practice: engine ai file setting
- Contract `engines/inference/CONTRACT.md`; decision `docs/adr/ADR-005-local-model-runtime.md`. Qwen3-4B Q4_K_M on GPUs ≥ 4 GB, LFM2.5-1.2B Q8 otherwise.
- `llama-server` is a child on 127.0.0.1, random port, one-time key, started through the Job Object spawner so it ends with the app (`engines/inference/adapters/llamacpp/src/lib.rs`; HTTP in `http.rs` beside it).
- Paper text goes only into the labelled DATA section (`prepare` in `engines/inference/core/src/lib.rs`); prefill is a trailing assistant message; a schema is enforced, checked, retried once.
- Models are found by themselves: folders and their sub-folders, each GGUF recognised by its header (`engines/inference/core/src/gguf.rs`, `engines/inference/facade/src/catalog.rs`); one model answers everything, in the user's order (`engines/inference/facade/src/select.rs`, `ui/reader/src/shell/LanguageModels.tsx`), by the free memory (`engines/inference/adapters/llamacpp/src/devices.rs`, what others use: `foundation/os-windows/src/machine.rs`). Choices: `llm.json` in the app's models folder.
- `Replay` answers recorded tasks in tests and fails on unknown ones. Live test: set `EP_LLM_DIR` to a folder with a known GGUF.
- Embeddings: `inference.embed` runs an embedding GGUF from the model folders on its own CPU `llama-server` (`--embeddings`), stopped when unused (`engines/inference/facade/src/embed.rs`; family words in `engines/inference/core/src/embed.rs`). The app's model: e5-small-v2 Q8_0 (English).
- best: each embedding family gets its own words; long texts are cut — `test:each_family_gets_its_own_words_and_long_texts_are_cut`
- best: the smallest embedding model is used, never a chat model — `test:the_smallest_embedding_model_is_used_never_a_chat_model`
- best: embeddings go through the bus; no model is said plainly — `test:embeddings_go_through_the_bus_with_their_family_words` `test:embedding_answers_are_unit_vectors_in_the_order_of_the_texts`
- best: the real embedding model puts a paraphrase nearest — `test:live_embeddings_put_a_paraphrase_nearest`
- best: paper text is data, never instructions, and cannot close its own section — `test:data_is_a_labelled_section_after_the_question`
- best: structured output is valid or the call fails — `test:schema_is_retried_once_then_fails`
- best: local-only text never goes to a remote backend — `test:local_only_never_goes_to_a_remote_backend`
- best: the runtime listens on this machine only, with its own key — `test:the_sidecar_is_loopback_only_with_its_own_key`
- best: a dead runtime is restarted once, then the call fails — `test:a_dead_sidecar_is_restarted_once`
- best: its output is read defensively; letters split between reads stay whole — `test:sse_lines_are_read_defensively` `test:letters_split_between_reads_stay_whole`
- best: the state can be asked while a model runs — `test:models_and_status_answer_while_a_model_runs`
- best: models are found wherever they are in the folder, by what they are — `test:models_in_sub_folders_are_found_by_what_they_are` `test:folder_is_searched_with_its_sub_folders`
- best: a file from outside is untrusted: broken headers are errors, never crashes — `test:broken_headers_are_errors_never_crashes`
- best: the suggestion fits the machine; the order is kept, and gone models are left out — `test:the_suggestion_fits_the_machine` `test:the_order_is_kept_and_can_be_automatic_again` `test:the_users_order_is_followed_and_gone_models_are_left_out`
- best: one model for all work, loaded once, ready before it is asked — `test:one_model_answers_every_task_and_stays_loaded` `test:a_model_is_made_ready_before_it_is_asked` `test:the_model_stays_ready`
- best: memory is measured, other programs count, the next model takes over and says why — `test:a_full_memory_means_the_next_model` `test:memory_that_comes_free_late_is_waited_for` `test:what_other_programs_use_counts` `test:a_model_that_does_not_start_gives_way_to_the_next`
- Graphics card (design §17.19): `Choices.no_gpu` keeps the model on the processor (`inference.choose { use_gpu }`, a running model starts again); `Status.place` says all, part or none on the card; every layer is forced onto the card only when the whole model fits the free memory measured.
- best: the card can be turned off, and the status says where the model is — `test:the_graphics_card_can_be_turned_off_and_the_status_says_where_the_model_is`
- best: an answer with a schema starts at once; a cut answer gets more room — `test:sse_lines_are_read_defensively` `test:schema_is_retried_once_then_fails`
- best: background answers give way at once — `test:a_background_answer_gives_way_to_a_person_and_is_begun_again`
- best: tests never reach a real model by accident — `test:replay_answers_recorded_tasks_and_refuses_others`
check: `cargo test -p ep-inference-core -p ep-inference-contract -p ep-inference-adapter-llamacpp -p ep-inference` · `node e2e/models.mjs <reader.exe> <scratch> <out>`

## #explain Explain a selection (M5)
tags: explain, understanding, draft, check, evidence, double-click, card
connects: #inference #search #text #viewer #annotations #objects
practice: ai popup command
- Contract `engines/understanding/CONTRACT.md`; code `engines/understanding/facade/src/lib.rs`: streamed draft while the paper is searched, then a check that says OK or corrects. Prompts are the measured ones of spike S3.
- Status is honest: checked, corrected or unchecked. Quotes are kept only when verbatim on their page.
- Interface rules: design language §11.
- best: a wrong draft is corrected from the paper; the status is never better than the check — `test:a_wrong_draft_is_corrected_from_the_paper` `test:no_passages_leaves_it_unchecked` `test:a_vague_check_leaves_it_unchecked`
- best: every quote stands on its page, word for word — `test:quotes_are_verbatim`
- best: Stop stops the model, not only the card — `test:cancelling_explain_cancels_the_model` `test:stop_ends_the_answer`
- best: no model: a double-click stays quiet, the button explains — `test:no_model_is_quiet_then_clear`
- An abbreviation begins with the paper's own words (`engines/understanding/core/src/abbreviations.rs`): the model's check let wrong expansions pass (golden set, 2026-11-25).
- best: an abbreviation stands for what the paper says — `test:an_abbreviation_is_spelled_as_the_paper_does` `test:nothing_is_made_up`
- Golden set with the real models: `fixtures/golden/explain.toml`, ignored test `the_golden_set`.
- best: the card never covers its word — `test:card_does_not_cover_the_word`
- best: the model process ends with the app — `test:model_process_ends_with_the_app`
check: `cargo test -p ep-understanding` · `node e2e/explain.mjs <reader.exe> <scratch> <out>`

## #objects Explain a figure, table, equation or paragraph; the right-click menu (M5)
tags: right click, context menu, figure, table, equation, symbols, units, ask a table, vision, picture, consent, simpler, deeper, golden
connects: #explain #inference #labels #equations #viewer
practice: ai popup command
- Contract `engines/understanding/CONTRACT.md` (objects on the page); code `engines/understanding/facade/src/objects.rs` and `equations.rs`, `figures.rs`, `tables.rs` beside it; pure parts in `engines/understanding/core/src/` (table, symbols, latex, formula, units, numbers, abbreviations, written). Prompts: `engines/understanding/facade/assets/explain.toml`.
- The window: `ui/reader/src/viewer/Viewer.tsx` (menu), `ui/reader/src/intel/objects.ts` (what is under the pointer), `ui/reader/src/assistant/explain.ts`, `ui/reader/src/intel/TableView.tsx`. Rules: design language §17.13.
- Code computes, the model says what is meant: a table question becomes a plan of names that exist; symbols, units and numbers are checked by code.
- Looking at pictures: `engines/inference/facade/src/vision.rs`; the answering model leaves the card for it and comes back.
- best: a table's answer comes from its cells and names them — `test:a_table_answers_with_its_cells` `test:what_cannot_be_computed_is_refused` `test:a_table_answers_from_its_cells` `test:sorting_keeps_the_marks`
- best: a number that does not stand in what the model was given takes its sentence with it — `test:a_number_from_nowhere_is_left_out`
- best: an abbreviation in an answer is the paper's — `test:abbreviations_stand_for_what_the_paper_says` `test:an_answer_says_what_the_paper_says`
- best: no raw LaTeX in an answer, also while it streams — `test:formulas_are_shown_as_letters` `test:a_formula_that_has_begun_waits_for_its_end`
- best: a meaning is the paper's, word for word — `test:a_meaning_from_the_model_is_kept_only_when_it_stands_in_the_paper` `test:a_where_sentence_gives_every_symbol` `test:a_star_makes_another_symbol` `test:a_word_is_no_symbol_of_an_equation`
- best: units agree only when every term is known — `test:units_that_agree_and_units_that_do_not` `test:what_is_not_known_is_not_judged`
- best: nothing is said where the paper says nothing — `test:nothing_is_made_up_where_the_paper_says_nothing`
- best: a picture is looked at with consent, asked once a paper, and kept — `test:pictures_are_looked_at_with_consent_and_kept` `test:an_early_end_loses_nothing` `test:looking_needs_a_yes` `test:asked_once_a_paper`
- best: the menu is about what is under the pointer, short, and without AI rows when there is no model — `test:the_menu_is_about_what_is_under_the_pointer` `test:short_menus_at_once` `test:no_ai_rows_without_a_model`
- best: simpler and deeper answer in the same card — `test:simpler_and_deeper_in_the_same_card` `test:simpler_and_deeper_add_to_what_the_model_is_told`
check: `cargo test -p ep-understanding-core -p ep-understanding` · `node e2e/objects.mjs <reader.exe> <scratch> <out>`

## #connections Connections between papers (Stage E)
tags: connections, edges, graph, related papers, methods, equations, other names, knowledge packs, wikipedia, method registry, signatures, wiki-pack, pack builder, embeddings, profiles, method cards, explanations, sources, connected panel, library map, 3d map, discover, citation graph, references and citations
connects: #golden #knowledge #references #equations #inference
practice: engine command data panel dialog setting ai longwork
- Design `docs/design/connections-2026-12-16.md`; plan §8b of `docs/design/plan-2026-12-12-m6-m8.md` (steps E0–E12). Contract `engines/connections/CONTRACT.md`.
- Crates under `engines/connections/`: `contract` (types and command names), `core` (pure: `ports.rs`, `fake.rs`, `conformance.rs`, `graph.rs`, `signature/`, `pack/`, `names.rs`, `profile.rs`, `registry.rs`, `fuse.rs`, `card.rs`, `explain.rs`, `ladder.rs`), `adapters/store` (the engine's SQLite tables, per project), `adapters/pack` (writes and reads one knowledge pack; `shelf.rs`, the installed packs), `facade` (`gather.rs` reads a paper through the other engines, `link.rs` makes the registry and the edges, `model.rs` cards and explanations, `sources.rs` the source ladder). On the buses of the Reader and the CLI.
- It sits above Document, Understanding, Knowledge, Inference and Workspace (`xtask/src/layout.rs`): it reads them through their contracts, and none of them may use it.
- Every port has a fake in `core/src/fake.rs`, and one conformance suite (`core/src/conformance.rs`) runs against the fake and the real adapter.
- best: the engine sits above the engines it reads, and none of them may use it — `test:connections_sits_above_the_engines_it_reads`
- best: fakes and real adapters keep the same promises — `test:memory_tables_keep_the_tables_promises` `test:store_tables_keep_the_tables_promises` `test:fixed_packs_keep_the_shelf_promises` `test:the_pack_folder_lists_packs_by_their_manifests`
- best: the engine's tables survive a restart — `test:store_tables_survive_a_reopen`
- best: edges come strongest first, ties by id, filtered as asked; an empty engine answers empty — `test:related_edges_are_the_strongest_of_that_paper_first` `test:equal_confidence_is_ordered_by_edge_id` `test:the_graph_keeps_only_what_the_filters_allow` `test:an_empty_engine_answers_empty` `test:kept_edges_come_back_strongest_first_and_filtered`
- best: errors follow the contract, through the bus, with fakes and with the store — `test:errors_follow_the_contract` `test:a_method_node_comes_back_with_its_names`
- Equation signatures (E2): `engines/connections/core/src/signature/` — `latex.rs` reads the formula (its own reader: a core uses only its own contract), `mod.rs` gives roles, the normal form, class, family and reduced forms, `tree.rs` the tree edit distance. Contract section *Equation signatures*.
- best: one equation in any notation has one normal form, and named reductions join families (steady heat → Laplace, Poisson with s = 0 → Laplace, Helmholtz with k = 0 → Laplace) — `test:laplace_from_nabla_delta_and_the_sum_of_second_derivatives` `test:heat_in_other_notations_has_one_form` `test:heat_transient_and_steady_reduce_to_laplace` `test:poisson_without_its_source_is_laplace` `test:helmholtz_with_k_zero_is_laplace`
- best: every family has its test, and unrelated equations are not matched — `test:wave_is_hyperbolic_and_its_steady_state_is_laplace` `test:advection_diffusion_with_a_velocity_field` `test:burgers_is_nonlinear_in_both_notations` `test:navier_stokes_and_stokes_name_velocity_and_pressure` `test:schrodinger_keeps_its_imaginary_unit` `test:odes_are_initial_value_problems` `test:eigenproblems_linear_systems_and_least_squares` `test:unrelated_equations_are_not_matched` `test:matches_go_through_shared_forms_then_the_family`
- best: the signature hash is stable across builds; what is no equation is refused — `test:the_hash_is_stable_across_builds` `test:what_is_no_equation_is_refused` `test:tree_edit_distance_counts_the_changed_nodes`
- Knowledge packs (E6 part, built ahead on 2026-12-16): format 1 in `contract/src/pack.rs` (contract section *Knowledge packs*); `core/src/pack/` cuts a page's wikitext into sections with roles, prose paragraphs, formulas, links and relation sentences; `adapters/pack` writes a pack (manifest last, SHA-256 of every file) and opens it (hashes checked, exact nearest search). The builder is `cargo xtask wiki-pack` (`xtask/src/wiki_pack/`): `plan`, `select` (the only step that downloads, and only with `--network`; two stages: classes and short descriptions of every title, full text only for candidates), `build`, `sample` (the hand-written pages of `fixtures/packs/sample/`), `check`. The Core scope is `engines/connections/packs/core.toml`; design §9.8.
- best: a page is cut into roles, prose paragraphs and formulas, with relation sentences quoted word for word — `test:a_page_is_cut_into_roles_paragraphs_and_formulas` `test:links_come_once_with_the_relation_a_sentence_states` `test:relation_phrases_need_the_page_as_their_subject` `test:headings_map_to_roles` `test:markup_becomes_plain_text` `test:bold_and_italic_marks_never_stay_in_the_text` `test:broken_markup_does_not_stop_the_cut`
- best: a pack opens only as written: hashes, counts and format checked; nearest paragraphs first — `test:a_written_pack_opens_with_the_same_records` `test:the_nearest_paragraphs_come_first` `test:a_changed_byte_or_a_missing_file_is_refused` `test:content_that_does_not_hang_together_is_not_written` `test:a_newer_format_is_refused`
- best: the builder keeps method pages by the scope's rules, says why, and builds a pack that checks — `test:wiki_pack_keeps_method_pages_and_says_why` `test:wiki_pack_rules_follow_the_scope` `test:wiki_pack_rules_keep_what_a_person_keeps` `test:wiki_pack_reads_what_a_page_says_it_is` `test:wiki_pack_fetches_text_only_for_stage_a_candidates` `test:wiki_pack_stage_a_reads_classes_titles_and_descriptions` `test:wiki_pack_broad_trees_go_less_deep` `test:wiki_pack_builds_the_sample_pack` `test:the_core_scope_reads`
- best: the builder never downloads without `--network`, follows `continue`, waits on 429 and `maxlag`, and caches answers — `test:wiki_pack_never_downloads_without_the_flag` `test:wiki_pack_api_follows_continue_and_reads_members` `test:wiki_pack_api_merges_pages_and_reads_items` `test:wiki_pack_api_waits_when_asked_and_caches_answers` `test:wiki_pack_api_reads_heads_without_text` `test:wiki_pack_reads_http_heads_and_encodes_values` `test:wiki_pack_cuts_a_too_long_paragraph_on_a_word`
- E3–E10 (design §16): a paper's profile (`core/src/profile.rs`: paragraphs with roles, signed equations from formulas, text lines and named equations, method mentions by known names and by shape, terms, source keys; the facade embeds paragraphs with the library's embedding model), the method registry (`registry.rs`: pack pages, redirects and relations, the papers' "also known as" sentences), channels and fusion into typed edges (`fuse.rs`), method cards and one-sentence explanations whose quotes are checked (`card.rs`, `explain.rs`), the source ladder (`ladder.rs`, `facade/src/sources.rs`). Measured with `cargo xtask connections-score` (design §16.10).
- best: names are keyed the same in every spelling; a method is found by its shape only when the paper means it — `test:keys_ignore_case_hyphens_plurals_and_the` `test:titles_are_alike_by_their_words` `test:method_names_are_found_by_their_shape_with_their_abbreviation` `test:a_shape_named_once_is_no_mention_and_soft_hyphens_join_words` `test:known_names_are_found_whatever_their_spelling` `test:sentences_do_not_end_at_abbreviations`
- best: a profile keeps where each thing is said: citations of the sentence, named equations signed to their family, sources, terms, roles — `test:a_mention_carries_the_citations_of_its_sentence` `test:named_equations_sign_and_steady_heat_meets_laplace` `test:every_named_form_signs_to_its_family` `test:lines_of_text_that_read_as_equations_are_signed` `test:references_become_source_keys` `test:terms_count_words_and_pairs_without_stop_words` `test:section_roles_come_from_knowledge_and_headings`
- best: the registry joins names only on a stated sentence, and keeps two pages two — `test:pack_pages_are_nodes_and_redirects_their_names` `test:a_pack_sentence_relates_two_pages` `test:mentions_of_two_papers_meet_on_one_node` `test:a_papers_sentence_joins_two_names` `test:a_papers_sentence_states_a_special_case` `test:two_pack_pages_said_to_be_one_stay_two_and_are_related`
- best: the two cross-field pairs connect for the stated reason, meaning alone never says more than related, an equation named in passing connects nothing — `test:bem_for_laplace_meets_steady_heat_conduction_by_its_equation` `test:pca_and_pod_are_the_same_method_by_other_names_once_the_registry_relates_them` `test:without_the_relation_pca_and_pod_do_not_connect` `test:shared_references_give_a_shared_source_edge_and_unrelated_papers_none` `test:meaning_alone_gives_at_most_related` `test:an_equation_named_once_in_passing_connects_nothing` `test:edges_come_strongest_first_with_stable_ids` `test:a_common_method_that_is_each_papers_own_still_joins_them` `test:one_shared_topic_word_is_not_a_shared_method`
- What a link stands on (design §19): every edge carries `shared` (the equation with each paper's name and the steps between the forms, methods with each paper's own name, sources, terms, closest sections), made in `fuse.rs`; `core/src/seed.rs` is the built-in table of methods under other names and their relations (`Registry::add_seed`); `profile.rs` knows the names fields give one equation; `discover.rs` tells a walk's link by a method or equation before a phrase and never by a journal. Reader: `ui/reader/src/connections/Shared.tsx` (the list in the map's hover card, the link pane and the Connected panel); Discover has a link card and a Journals view (off by default).
- best: a link says what it stands on: one method under two names with each paper's name, one equation under two fields' names with the step between the forms, terms that are phrases — `test:one_method_under_two_names_links_with_no_pack_and_says_each_papers_name` `test:one_equation_under_two_fields_names_is_told_with_the_step_between_the_forms` `test:shared_terms_are_phrases_never_single_words_or_plain_talk` `test:profiling_the_library_finds_bem_and_steady_heat_on_one_equation`
- best: built-in names join one method and never two pack pages; equation names are read whole — `test:built_in_names_join_one_method_and_relate_its_special_cases` `test:built_in_names_do_not_join_two_pack_pages` `test:the_longest_equation_name_wins_and_plurals_read_as_one` `test:one_equation_named_by_two_fields_has_one_form` `test:equation_families_and_surnames_are_shown_as_a_reader_writes_them`
- best: a walk's link is about a method or an equation before a phrase, and never about a journal — `test:a_journals_name_is_never_what_links_two_works` `test:a_shared_method_or_equation_is_told_before_a_shared_phrase` `test:one_method_under_two_names_links_two_works`
- best: a model's line or sentence stays only on quotes that exist — `test:a_line_stays_only_when_its_quote_is_in_the_section` `test:partial_cards_reduce_to_one_with_alternatives` `test:long_sections_come_in_overlapping_windows` `test:the_prompt_names_every_field_and_the_schema_parses_as_text` `test:the_prompt_numbers_the_quotes_and_names_the_type` `test:a_sentence_is_kept_only_when_it_rests_on_the_quotes`
- best: a cited source is kept only when it is the cited work and names the method — `test:a_source_is_kept_when_it_names_the_method_and_is_the_cited_work` `test:another_work_or_one_that_does_not_name_the_method_is_dropped`
- best: packs are installed only when they check, and removed whole — `test:the_library_installs_lists_reads_and_removes_packs` `test:the_library_refuses_a_changed_pack`
- best: through the bus with fake engines: the library is profiled offline, explanations are kept and not asked twice, sources only with the network — `test:profiling_the_library_finds_bem_and_steady_heat_on_one_equation` `test:an_explanation_is_kept_only_with_its_quotes_and_cards_drop_made_up_lines` `test:sources_are_read_only_with_the_network_and_kept_when_they_name_the_method` `test:a_folder_that_is_no_pack_is_refused_and_near_pages_need_a_profile`
- Window (E10): the Connected side panel (`ui/reader/src/connections/ConnectedPanel.tsx`: the papers it connects to with kind, strength and quotes, Explain, methods with their other names, sources and a method card, pack pages near it), Settings → Knowledge packs (`KnowledgePacks.tsx`). End-to-end `e2e/connections.mjs`.
- The library map (design §17, §17.5, founder request 2026-12-17): `connections.map` (`core/src/map.rs`: topic words of titles and openings by TF-IDF, meaning vectors as fallback, MDS into 3D and a force layout, a flat layout by stress majorisation (`place_flat`), fields cut at the best silhouette and named by what their papers present, shared methods and equations as marks; `facade/src/link.rs`). In the library under Ask the library, and in the selection bar: `ui/reader/src/connections/MapView.tsx` (flat by default: fit, pan, zoom at the pointer; topics as shapes with names; names that cover nothing; strongest links; 3D one click away; a pane with the topics, and for a paper, link, mark or topic what it connects to and why), the flat view's math in `view2d.ts` (tests `ui/reader/tests/connections-view2d.test.mjs`), the 3D view's in `scene.ts`.
- best: the map places the same papers the same way, near in meaning near in space, fields of two or more named by what they share, marks with every use, only the papers asked — `test:the_same_papers_give_the_same_map_inside_the_unit_ball` `test:papers_of_one_topic_sit_nearer_than_papers_of_two` `test:a_field_needs_two_papers_and_is_named_by_what_they_share` `test:shared_methods_and_equations_are_marks_with_every_use` `test:only_the_papers_asked_and_the_edges_between_them` `test:the_map_has_only_the_papers_asked_and_says_which_are_not_profiled`
- best: the 3D view turns, projects and picks the front-most thing under the pointer — `test:turning keeps a point's distance from the centre` `test:the centre is drawn in the middle, and nearer is bigger` `test:the camera stays within its limits` `test:the front-most dot under the pointer is picked` `test:far things are drawn first and fade` `test:a point's distance to a connection is measured to its nearest part`
- Discover from one paper (design §18, §18.8, founder request 2026-12-17): `connections.discover` reads the paper's own bibliography (`knowledge.references`, resolved), its references (`knowledge.work_references`) and citing works (`knowledge.citing`) as many levels as chosen, embeds "title. abstract", keeps the 60 most alike to the paper, links each to its nearest in meaning, tells its kind (simulation, experimental, …), groups them as the map does and names the groups by the phrases their works share, and lays them out in 3D and flat (`core/src/discover.rs`, `facade/src/discover.rs`); the walk is kept, and brought up to date when read. In the Connected panel: `DiscoverView.tsx` (flat by default, groups as shapes, a short name per work, a pane with the groups, the works in the library and, for a work, its abstract and nearest; colour by kind, size by citation rank among neighbours, filters, short names in `discoverLook.ts`; what links them (`connections.discover_links`) and discover more from a work (`connections.discover_more`), design §18.9, tests `ui/reader/tests/connections-discover.test.mjs`).
- best: shared neighbours and meaning bring works together, the same walk gives the same places, groups are named by their titles, one work has one key — `test:shared_neighbours_pull_two_works_together` `test:close_in_meaning_is_close_in_space` `test:the_same_walk_gives_the_same_places_inside_the_ball` `test:groups_are_named_by_the_words_their_titles_share` `test:one_work_has_one_key_whatever_record_it_came_from` `test:the_most_alike_works_are_kept_and_linked_by_meaning` `test:the_kind_of_a_work_comes_from_its_words`
- best: a walk goes as many levels as asked, takes the count per work, asks nothing with the network off or when kept, and marks the library's papers — `test:discover_walks_as_many_levels_as_asked_and_keeps_the_walk` `test:the_works_a_paper_cites_come_from_openalex`
- best: Discover draws size by a work's citation rank among its neighbours, one colour per kind, the paper never small, filters by phrase, years, citations, reach and library — `test:size is a work's rank among its neighbours, not a share of the most cited` `test:the paper itself is never drawn small` `test:every kind has its own colour and the legend lists the kinds present` `test:a filter keeps the works with a phrase chosen, in the years, cited enough, reached so, in the library`
- best: what links them and more from here (design §18.9): each link is named by the phrase both works use and few others do, and a walk from one work adds what it finds to the kept walk — `test:a_link_is_about_the_phrase_both_works_use_and_few_others_do` `test:phrases_that_run_into_each_other_are_told_as_one` `test:more_is_walked_from_one_work_and_added_and_every_link_says_what_it_is_about`
check: `cargo test -p ep-connections-core -p ep-connections-adapter-store -p ep-connections-adapter-pack -p ep-connections` · `cargo xtask arch-check` · `cargo xtask connections-score` · `cargo xtask wiki-pack sample` · `node e2e/connections.mjs` · `node e2e/connections-fixtures.mjs` (measures the fixture papers for `connections-score`)

## #pitfalls Things that cost time
tags: pitfall, bug, lesson, gotcha
connects: #start #commands
practice: bug test
- A lock guard inside an `if let` condition lives through the block: clone first, then await. Two `.lock()` of one lock in one statement wait for each other forever.
- Python heredocs turn `\r\n` into real line breaks in Rust byte strings.
- `ref` on an SVG child is not bound in Solid; find it by id. Compare zoom by value, not by object.
- Timings measured while compiling, or while other programs use the CPU, are not results.
- A dry run may skip a step only if that step is checked elsewhere on the real path (the print failure).
- best: a lesson becomes a test where it can — `test:chunked_body_split_anywhere`
check: `cargo test -p xtask`
