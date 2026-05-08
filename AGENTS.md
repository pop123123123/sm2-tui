# AGENTS.md — SM-TUI

## Project Overview

SM-TUI is a Rust terminal UI application (ratatui + crossterm) that wraps the
Sentence Mixing 2 Python CLI (`sm/`) as its backend. It provides an interactive
interface for building video projects with multiple audio sources, speakers, and
sentences.

The crate name is `sm-tui`, edition 2021. Both `src/lib.rs` (library target for
integration tests) and `src/main.rs` (binary target) exist.

## Build & Run

```bash
cargo build                    # Build
cargo run                      # Run the TUI
cargo check                    # Quick type check
cargo clippy                   # Lint
cargo fmt                      # Format
cargo test                     # Run all tests (~161 tests)

# Fast tests only (skip real-backend tests):
cargo test --lib --tests -- --skip backend --skip scenario

# Real backend pipeline test (requires Python backend + network):
cargo test --test backend_cli_tests -- test_full_backend_pipeline
cargo test --test scenario_tests  -- test_e2e_scenario
```

## Test Architecture

```
tests/
  common/mod.rs          — TestApp harness (mock backend channels, input simulation, event injection)
  project_tests.rs       — 17 tests: serialization, SentenceStatus, AttemptStatus, GlobalParams defaults
  action_tests.rs        — 54 tests: every keybinding → correct Action enum for all 7 dispatch layers
  dispatch_global.rs     — 19 tests: Quit, Save, SaveAs, modal open/close, confirm, input flow
  dispatch_sentences.rs  — 13 tests: nav, sentence CRUD, move, run pipeline, focus switching
  dispatch_attempt.rs    — 11 tests: candidate nav, attempt management, UseCandidate chain
  dispatch_modal.rs      — 21 tests: Sources/Speakers/Params/Help/Export modal actions
  backend_events.rs      — 17 tests: synth→match→render cascade, errors, ingest, index, clone, diarize
  schema_tests.rs        — 10 tests: every fixture JSON has expected field types and shape
  backend_cli_tests.rs   —  4 tests: run real Python CLI, validate stdout is valid JSON (last-line for diarize)
  scenario_tests.rs      —  1 test: full end-to-end via dispatch()+real backend (yt-ingest→index→clone→synth→match→render)
  fixtures/              — 10 JSON files matching real Python CLI output shapes for schema validation
```

### TestApp harness (`tests/common/mod.rs`)

- `TestApp::new()` — creates an `App` with mock backend channels (no real subprocesses)
- `add_sentence_via_input(text)` — simulates the full input flow (open prompt → type → confirm)
- `drain_cmds()` — collects all `BackendCmd` sent to the mock channel
- `inject_event(event)` — sends a `BackendEvent` through the channel and processes it

Use mock backend tests for dispatch/state logic. Use real backend tests (backend_cli_tests,
scenario_tests) to catch JSON format drift and stdout/stderr contamination.

## Backend Communication Model

The TUI executes the Python CLI (`sm/cli.py`) as subprocesses via `tokio`:

- **Invocation**: `uv run python -m sm.cli <subcommand> ...` from the backend path.
- **Stdout**: One JSON line on completion (`{"ok": true, ...}`). All diagnostic `print()`
  calls in the Python backend MUST go to stderr (`file=sys.stderr`), never to stdout.
- **Stderr**: JSON-line progress events (`{"event": "start"|"progress"|"done", ...}`).
- **Fast reads**: Direct `rusqlite` queries on `sm_data/index.db` for listing sources/speakers.

### Backend runners

Two subprocess runners in `backend.rs`:

| Runner | Behavior | Used by |
|--------|----------|---------|
| `run_command()` | Reads stdout **line-by-line**, keeps **last** line as JSON. Reads stderr line-by-line for progress events. | synth, match, index, **diarize** |
| `run_command_no_progress()` | Reads **all** stdout via `wait_with_output()`, parses entire output as single JSON. | render, clone, ingest, yt-ingest, reconcile, render-video |

`RunDiarize` was switched from `run_command_no_progress` to `run_command` because
the Nemo library writes initialization logs to **stdout**, which would corrupt the
JSON output if all stdout were parsed as a single value. Last-line parsing tolerates
the Nemo log lines before the JSON.

### JSON contract

ALL `--json` commands MUST produce exactly one valid JSON line on stdout. Any `print()`
to stdout alongside the JSON will corrupt the output and cause "Invalid JSON output".
The Python backend was audited and fixed — all diagnostic output now goes to stderr.

### Error reporting on non-zero exit

When a Python subprocess exits non-zero, `run_command` now captures the last stderr line
AND the stdout content (which contains the JSON error from `_fail`) to produce a
meaningful error message. Previously the diagnostic was lost and only "Process exited
with status: 1" was shown.

The backend path is resolved in this priority order:
1. CLI flag `--backend-path`
2. `SM_BACKEND_PATH` env var
3. `~/.config/sm-tui/config.toml` → `backend_path` field
4. Current working directory

## Concurrency Architecture

Two threads communicate via `mpsc::unbounded` channels:

```
Main thread (ratatui event loop, 8ms poll)
  │
  ├── crossterm::poll(8ms) → handle keys
  ├── backend.try_recv()   → drain backend events
  ├── check mpv alive
  ├── terminal.draw(render)
  │
  └── cmd_tx.send(BackendCmd) → spawns Python subprocess in background

Background thread (tokio::spawn)
  │
  ├── cmd_rx.recv() → spawn Python subprocess
  ├── read stderr line-by-line (async) → event_tx.send(Progress)
  ├── read stdout → event_tx.send(Done / Error)
```

Key design point: The UI is **never blocked**. Backend work runs on the tokio
thread. The main loop polls both keyboard events and a non-blocking
`try_recv()` on the event channel at every 8ms tick.

Consistency guarantees on cancel/restart:
1. Python backend uses `.tmp` + `rename` for atomic cache writes.
2. `verify_cache_files()` downgrades statuses if files are missing on load.
3. Cancelling a pipeline kills the subprocess and resets step statuses to
   `NotStarted`. Races with late completion are harmless — the result is
   discarded because the `active_tasks` entry is already removed.

## Source Layout & Responsibilities

```
src/
  main.rs          — Tokio runtime init, raw mode, event loop (poll → dispatch → render)
  config.rs        — Backend path resolution (CLI flag, env, config.toml)
  action.rs        — Action enum (all keybindings map to Action), key_to_action() dispatcher
  app.rs           — App state struct (all UI state, project, focus, modals, tasks)
                     — dispatch() routes Action to dispatch_sentences/attempt/modal
                     — Pipeline orchestration (run_pipeline → synth → match → render chain)
                     — Input handling (text input + confirm/cancel + raw key editing)
                     — Backend event handling (apply_task_result: synth→match→render cascade)
  project.rs       — Serde models: Project, Sentence, Attempt, AttemptStatus, Metrics, etc.
                     — load/save (JSON), status_summary(), next_source_id(), UUID generation
  backend.rs       — Python subprocess management via tokio
                     — BackendCmd enum (RunSynth, RunMatch, RunRender, RunIndex, etc.)
                     — BackendEvent enum (TaskStarted, Progress, TaskDone, TaskError, TaskCancelled)
                     — Two subprocess runners: run_command (with --progress stderr) and
                       run_command_no_progress (quick, reads stdout on completion)
  db.rs            — Direct rusqlite reads on sm_data/index.db (list_sources, list_speakers, etc.)
  player.rs        — mpv IPC via Unix domain socket for audio playback
                     — MpvHandle: play, play_segment, toggle_pause, seek, volume, is_alive, stop
                     — Unix-only (uses UnixStream), compile_error! on non-Unix
                     — CRITICAL: --input-ipc-server=<path> requires the = sign; two separate
                       args (--input-ipc-server <path>) causes mpv to exit instantly with a
                       parse error. Use format!("--input-ipc-server={}", socket_path.display()).
  ui/
    mod.rs         — Root render(): vertical layout (status | main | keyhint | progress)
                     — Horizontal split: 30% left (sentences), 70% right (attempt)
                     — Overlays: modals, confirm, input, flash
    theme.rs       — Color constants (BG=Black, FG=White, ACCENT=Cyan, etc.) and style helpers
    status.rs      — Top bar: project name, counts, lambda params (right-aligned)
    keyhint.rs     — Bottom bar: normal mode shows key shortcuts (a:add e:edit ...).
                     — When audio is playing, shows ▶ Playing ... with mpv transport controls
                       (Space pause, s stop, ←/→ seek, ↑/↓ vol). Controlled via playing_label field.
    progress.rs    — Progress Gauge widget during backend operations
    flash.rs       — Ephemeral notification at top of main area
    sentences.rs   — Left panel: List of sentences with status icons (○/◉/●/✕)
    attempt.rs     — Right panel: sentence text, step status bar, attempt nav, candidates list, metrics
    timeline.rs    — Span timeline bar + span detail list (reads plan JSON, renders colored blocks)
    widgets.rs     — SpanInfo struct, render_span_timeline(), step_icon(), truncate(), format_ms()
    modals.rs      — Modal overlay routing + render functions for Help, Sources, Speakers, Params, Export
    input.rs       — Text input prompt at bottom with cursor rendering
    confirm.rs     — Centered yes/no dialog block
```

## Key Data Model (project.rs)

- **Project**: version, name, optional backend_path, GlobalParams, Vec<Source>, Vec<Speaker>, Vec<Sentence>
- **Sentence**: uuid id, text, speaker_label, optional target_speaker_label, Vec<Attempt>, selected_attempt_idx, export_selected (bool, for Export modal)
- **Attempt**: uuid id, tts_wav, candidate_index, plan_path, output_wav, params (lambda_*), candidates Vec<CandidateInfo>, status (synth/match_/render: StepStatus), optional error, optional metrics
- **GlobalParams**: lambda_dur (0.10), lambda_cut (0.02), lambda_contiguity (0.01), n_candidates (5), keep_candidates (5), crossfade_ms (7)
- **StepStatus**: NotStarted | Running | Done | Error

## Pipeline Flow

1. User presses `r` → `run_pipeline(sentence_id)` is called.
2. A new `Attempt` is created with `synth = Running`.
3. `BackendCmd::RunSynth` is sent to the background thread.
4. Backend spawns `uv run python -m sm.cli synth ... --json --progress`.
5. Progress events on stderr are forwarded as `BackendEvent::Progress`.
6. On completion stdout JSON is parsed → `apply_task_result` handles it:
   - **synth done**: updates attempt with candidates, then automatically sends RunMatch.
   - **match done**: updates attempt with plan_path, then automatically sends RunRender.
   - **render done**: updates attempt with output_wav + metrics, auto-saves project.
7. On error: step status set to Error, error message stored, flash shown.

The full chain is: synth → match → render, each step automatically triggering
the next on successful completion. 

## Speaker Management

Speakers exist in two places:
1. **Python DB** (`sm_data/index.db` `speakers` table) — authoritative source, created by
   yt-ingest, diarize+reconcile, etc.
2. **`project.speakers`** — local mirror, auto-populated via `sync_speakers_from_db()`

`sync_speakers_from_db()` is called after every backend task that may create speakers
(ingest, index, clone, diarize) and on project load. It reads the DB speakers table
and adds any missing entries to `project.speakers`.

The Sources modal (F2) displays the assigned speaker label per source. The Speakers
modal (F3) shows source counts and reference clip status. `p` in F3 previews the
speaker's reference audio via mpv.

`CloneSpeaker` automatically finds the first source audio for a speaker and passes it
as `--ref` to the clone command, eliminating the need for manual reference selection.

## Input Handling (UTF-8)

Text input (`handle_input_key` in `app.rs`) uses character boundaries, not byte offsets:
- Cursor movement (`Left`/`Right`) uses `floor_char_boundary`/`ceil_char_boundary`
- `Backspace` removes the previous character using `floor_char_boundary(cursor - 1)`
- `Char(c)` advances cursor by `c.len_utf8()` bytes
- `input.rs` render uses `floor_char_boundary(cursor)` before slicing the buffer

Multi-byte characters (é, à, ñ, emojis) are fully supported.

## Focus Model

- `Focus::Sentences` — sentence list is active (Tab switches to Attempt)
- `Focus::Attempt` — attempt details are active (Tab/ShiftTab switches to Sentences)
- Modals: Sources (F2), Speakers (F3), Params (F4), Export (F5), Help (F1)
- Esc always means "go back" (close modal, cancel input, dismiss confirm)
- Text input mode preempts all other key handling
- Confirm dialog mode preempts all other key handling (Enter=Confirm, Esc=Cancel)

## Coding Conventions

- **No comments** unless asked — the code should be self-documenting.
- Use existing module patterns: each new UI panel gets its own file in `ui/`.
- Follow the existing dispatch pattern: `Action` enum variant → `app.rs` match arm.
- Keep rendering functions as free functions taking `(Rect, &mut Buffer, &App)`.
- Use `theme.rs` for all colors and styles — never hardcode colors in widgets.
- Prefer `clone()` on `ListState` for rendering (ratatui requires mutable state).
- Use `anyhow::Result` for fallible operations, propagate with `?`.
- Data models use `serde` derives; `#[serde(default)]` for new fields, `skip_serializing_if` for optional fields.
- Backend commands must always carry a `task_id: u64` allocated by `alloc_task_id()`.
- Mutable borrows on `project.sentences` must be short-lived; collect data in local variables before mutating.
- Use `self.flash()` for user-facing notifications (Info/Error/Success).
- Confirm dialogs are set via `self.confirm_state = Some(ConfirmDialog { ... })`.
- Text input is set via `self.input_state = InputState { active: true, ... }`.

## Dependencies

| Crate | Version | Purpose |
|-------|---------|---------|
| ratatui | 0.30 | TUI framework (widgets, layout) |
| crossterm | 0.29 | Terminal backend + event polling |
| tokio | 1 (full) | Async runtime for background subprocess |
| serde + serde_json | 1 | Project file serialization (JSON) |
| rusqlite | 0.31 (bundled) | Direct SQLite reads |
| clap | 4 (derive) | CLI argument parsing |
| dirs | 5 | Config/data directory resolution |
| uuid | 1 (v4) | Sentence/attempt ID generation |
| anyhow | 1 | Error handling |
| toml | 0.8 | Config file parsing |

## mpv Integration

- Spawned as a child process with `--input-ipc-server=/tmp/sm-tui-mpv-<pid>.sock`.
- **The `=` sign is mandatory** — `--input-ipc-server <path>` as two separate
  args causes mpv to exit instantly with a parse error. Always use
  `format!("--input-ipc-server={}", path)`.
- Controlled via JSON commands over Unix socket.
- Supports play_segment (--start --length) for span preview.
- `is_alive()` checks `child.try_wait()`; dead players are cleaned up in main loop.
- `Drop` impl sends quit command and cleans up socket file.
- stderr is `/dev/null` to suppress mpv's diagnostic output (hides real errors too).

## Candidate Playback

- **Attempt panel** (`Focus::Attempt`): pressing `p` plays the **highlighted candidate's TTS
  file** (from `candidate.path`). If no candidate is highlighted (empty list or no selection),
  falls back to playing the final `output_wav`.
- **Sentences panel** (`Focus::Sentences`): pressing `p` plays the selected sentence's
  final rendered output via `preview_output()`.
- On playback start, `playing_label` is set (e.g. `"Playing candidate 1"`) and the keyhint
  bar switches to show mpv transport controls.
- `playing_label` is cleared when mpv finishes (detected via `is_alive()` in main loop) or
  when the user presses `s` (Stop).
- Span preview (`1`-`9`, `Shift+P`) sets `previewing_span` for timeline highlighting.
  Playing a candidate/output clears `previewing_span`.

## Export Modal (F5)

- Shows a scrollable list of all sentences with `[*]`/`[ ]` selection markers and
  `✓`/`·` render status icons.
- **Space** toggles `export_selected` on the highlighted sentence.
- **a** selects all sentences that have `render = Done`; **n** deselects all.
- **v** toggles video export mode (`export_video` on App, shown as `Video`/`Audio only`).
- **j/k/↑/↓** navigate, **g/G** jump to top/bottom, **Enter**/confirm closes (export stub),
  **Esc** closes.
- Header shows renderable count, selected count, and current mode.
- `export_selected` is persisted in the project JSON (`#[serde(default)]`).

## Error Handling Philosophy

- Backend subprocess errors → `BackendEvent::TaskError` → attempt status set to
  Error + flash message.
- Process exit with non-zero → task error with exit status.
- Invalid JSON from backend → treated as task error with code "INTERNAL".
- File not found / parse errors in UI → flash message (non-fatal).
- No panics in production paths — use `?` and `anyhow::Result`.

## What NOT to Do

- Do not add comments to code.
- Do not create markdown documentation unless explicitly asked.
- Do not hardcode colors outside `theme.rs`.
- Do not block the main thread — all I/O must be on the tokio runtime.
- Do not mutate `project.sentences` across await points (though currently the UI
  thread doesn't await; backend events are processed synchronously in `try_recv()`).
- Do not spawn mpv for very short segments (< 0.1s).
- The project file format is `project.sm2.json` — do not change this extension.
