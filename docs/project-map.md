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
tags: text, analysis, preparation, stages, cache, single flight
connects: #pdfium #search #ocr #labels #equations
practice: fact longwork
- One text extraction per page shared by search, preparation and the text layer; one analysis per file at a time (`engines/document/facade/src/intel.rs`).
- Stages: text → OCR → outline → objects → links → equations. "Prepared" is published before the slow equations stage too.
- Bump `INTEL_IMPL` when results change, or old caches are served.
- best: text can be selected on a large book at once — `test:text_selectable`
- best: documents that are not papers get nothing academic invented — `test:non_academic_documents`
check: `cargo test -p ep-document --test intel`

## #search Search and the find bar
tags: search, find, ctrl+f, stream, hits, next, previous
connects: #text #viewer #bus #explain
practice: command longwork panel
- `document.search` streams: 12 pages a batch, nearest page first; a newer search in the same group cancels the old one.
- There is one search: Ctrl+F and the side panel share `ui/reader/src/viewer/find.ts`.
- User rule: results appear at once and the count grows; never wait for the whole run.
- best: hits arrive while the search runs — `test:find_streams`
- best: limits cut hits, never counts — `test:limits_cut_hits_but_not_counts`
check: `cargo test -p ep-document-core search`

## #labels Captions, figure and table numbers
tags: caption, figure 2.3, label, contents, continued
connects: #text #equations #viewer
practice: fact
- The CAPTION rule in `engines/document/core/src/intel/layout.rs` takes multi-level numbers (2.3, A.1, S2, IV), rejects sentences and "(Continued)"; contents merge by label.
- Without the layout model, `caption_area()` finds the picture.
- best: a label keeps its printed number; a sentence is not a caption — `test:labels_keep_the_printed_number_and_sentences_are_not_captions`
check: `cargo test -p ep-document-core intel`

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
- Was wrong until 2026-11-24: interface font never fitted, heights not updated on zoom, copy took whole words.
- best: what is blue is what is copied, letter for letter — `test:blue_is_what_is_copied`
- best: words are fitted to print at every zoom — `test:words_fit_the_print` `test:words_fit_after_zoom`
- best: the pointer finds the printed letter — `test:pointer_finds_the_letter`
- best: pages are kept by their number; scrolling, zooming and a new window size never make them anew — `test:a_selection_survives_scrolling`
check: `node e2e/selection.mjs <reader.exe> <scratch> <out>`

## #annotations Highlights, notes, selection bar
tags: highlight, annotation, comment, selection bar, notes, undo
connects: #viewer #explain
practice: popup data
- Selection as character ranges: `ui/reader/src/annotations/selection.ts`; the bar: `ui/reader/src/annotations/SelectionBar.tsx`; saving into the PDF: ADR `docs/adr/ADR-006-annotation-model-and-writer.md`.
- Notes and "Add to notes" chips: `ui/reader/src/notes/state.ts`.
- best: a mark is stored at once and survives a restart — `test:annotations_after_restart`
- best: a failed edit changes nothing — `test:failed_edit_changes_nothing`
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
check: `node e2e/notes.mjs <reader.exe> <scratch> <out>`

## #layout Sizes, dialogs and Settings
tags: layout, dialog, settings, sheet, overflow, spill, width, scroll, text size, small window, panels
connects: #viewer #models #inference #print #library
practice: page popup dialog panel setting
- Rules: design language §5.4 and §9.9; where they come from: `docs/design/review-2026-11-24-layout.md`.
- One `Dialog` in `ui/kit/src/components.tsx`, sizes in `ui/kit/src/kit.css` (440, sheet 640); the body scrolls. Settings: `ui/reader/src/shell/Settings.tsx`.
- The paper keeps 320 px; side panels give way in `ui/reader/src/shell/frame.ts`.
- `ui/kit/scripts/widths.mjs` refuses widths on content (`pnpm lint`); a new surface is added to its list.
- best: the container owns the width, nothing spills — `test:nothing_spills_out_of_its_box`
- best: no control is cut off, nothing leaves the window — `test:no_control_is_cut_off` `test:nothing_leaves_the_window`
- best: controls do not touch — `test:controls_do_not_touch`
- best: the paper keeps its room — `test:paper_keeps_room`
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
tags: library, covers, rename, remove, undo
connects: #start #annotations
practice: page data
- `ui/reader/src/shell/LibraryView.tsx`: list and cover views, rename, remove with Undo. Removed papers are purged when the library is next opened (`engines/workspace`).
- best: a removed paper can be brought back until the library is next opened — `test:remove_restore_and_purge_on_next_open`
check: `cargo test -p ep-workspace` · `node e2e/library.mjs <reader.exe> <scratch> <out>`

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
- best: words and meaning are fused, then a short list re-ranked by code — `test:what_both_lists_find_comes_first` `test:with_an_embedder_meaning_is_searched_too_and_the_index_is_kept`
- best: the budget is measured, not assumed (100k passages, < 50 ms) — `test:search_over_100k_passages_is_within_budget`
- best: retrieval is measured on the golden set (recall@10, every passage located) — `test:golden_passages_are_located_and_found`
check: `cargo test -p ep-knowledge-core -p ep-knowledge-adapter-tantivy -p ep-knowledge --test passages --test golden_chat` · `cargo test -p ep-knowledge-adapter-tantivy --release --test budget -- --ignored --nocapture`

## #chat Chatting with papers (M6)
tags: chat, paper chat, pdf chat, composer, send key, ctrl+enter, web search, wikipedia, web cites, markdown answer, outside sources, outside the paper, ask the paper, several papers, collection, cite, citation, evidence, find_in_paper, tool, cannot answer, does not say, history, stop, golden chat
connects: #passages #knowledge #inference #search #explain
practice: command engine ai page
- Contract `engines/knowledge/CONTRACT.md` (*Chatting with papers*). Pure: `engines/knowledge/core/src/chat.rs` (exact terms of a question, numbered evidence, cites, number checks). Steps: `engines/knowledge/facade/src/chat.rs`. Kept by Workspace as `chats/<id>.json` (`workspace.save_chat`).
- Code searches first (passages and exact words); the model then chooses `answer`, `find_in_paper`, `search` or `cannot_answer` with an enforced schema (task `chat.step`, at most 3 tool steps), and writes the answer streamed (task `chat.answer`, `[n]` cites). Nothing found → "The paper does not say." without asking a model.
- Measured with Qwen3-4B on the golden chat set: cites the page 0.82, unanswerable 8/8, 3–5 s an answer (`--ignored` test).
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
tags: provenance, history, memory, forget, delete history, correct, correction, edit memory, what ai said, model, assets, prompts, sources, annotation changes, audit
connects: #chat #explain #annotations #knowledge #library
practice: command engine ai page
- Contracts: `engines/knowledge/CONTRACT.md` (*Provenance*), `engines/workspace/CONTRACT.md` (`workspace.add_provenance` …). Store: `engines/workspace/facade/src/provenance.rs` (`provenance/<id>.json` in the library folder). Recording: `engines/knowledge/facade/src/provenance.rs` (chat turns from `finish` in `chat.rs`; `understanding.explained` and `document.annotations_changed` with `changes`, listened to from `register`).
- Reader: `ui/reader/src/history/HistoryPanel.tsx` (left panel *History*, design §17.17); deleting asks through the confirm dialog (`ask` in `App.tsx`, with its own detail text).
- best: every AI output and annotation change is kept with model, prompts and sources, and can be corrected and deleted — `test:every_ai_output_and_annotation_change_is_kept_and_can_be_corrected_and_deleted`
- best: the store lists newest first, keeps a correction beside the original, deletes only after approval — `test:provenance_is_kept_listed_newest_first_corrected_and_forgotten`
- best: the person sees, corrects and deletes the history of a paper — `test:question_and_highlight_listed_newest_first` `test:correction_kept_beside_the_original` `test:entry_deleted_after_confirming`
check: `cargo test -p ep-knowledge --test provenance` · `cargo test -p ep-workspace --test folders` · `node e2e/history.mjs <reader.exe> <scratch> <out>`

## #inference Language models (M5)
tags: inference, llm, model folder, search models, suggestion, order, first choice, second choice, fallback, memory full, vram, keep ready, slow, gguf, llama.cpp, sidecar, qwen, replay, schema, vulkan, cuda
connects: #explain #bus #natives #models
practice: engine ai file setting
- Contract `engines/inference/CONTRACT.md`; decision `docs/adr/ADR-005-local-model-runtime.md`. Qwen3-4B Q4_K_M on GPUs ≥ 4 GB, LFM2.5-1.2B Q8 otherwise.
- `llama-server` is a child on 127.0.0.1, random port, one-time key, started through the Job Object spawner so it ends with the app (`engines/inference/adapters/llamacpp/src/lib.rs`; HTTP in `http.rs` beside it).
- Paper text goes only into the labelled DATA section (`prepare` in `engines/inference/core/src/lib.rs`); prefill is a trailing assistant message; a schema is enforced, checked, retried once.
- Models are found by themselves: folders and their sub-folders, each GGUF recognised by its header (`engines/inference/core/src/gguf.rs`, `engines/inference/facade/src/catalog.rs`); one model answers everything, in the user's order (`engines/inference/facade/src/select.rs`, `ui/reader/src/shell/LanguageModels.tsx`), by the free memory (`engines/inference/adapters/llamacpp/src/devices.rs`, what others use: `foundation/os-windows/src/machine.rs`). Choices: `llm.json` in the app's models folder.
- `Replay` answers recorded tasks in tests and fails on unknown ones. Live test: set `EP_LLM_DIR` to a folder with a known GGUF.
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
