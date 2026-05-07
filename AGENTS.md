# AGENTS.md — SM-TUI

## Project Overview

SM-TUI is a Rust terminal UI application (ratatui + crossterm) that wraps the
Sentence Mixing 2 Python CLI (`sm/`) as its backend. It provides an interactive
interface for building video projects with multiple audio sources, speakers, and
sentences.

The crate name is `sm-tui`, edition 2021.

## Build & Run

```bash
# Build
cargo build

# Run
cargo run

# Check types
cargo check

# Lint
cargo clippy

# Format
cargo fmt

# There are no tests currently — verify by building and running cargo check after changes.
```

## Backend Communication Model

The TUI executes the Python CLI (`sm/cli.py`) as subprocesses via `tokio`:

- **Invocation**: `uv run python -m sm.cli <subcommand> ...` from the backend path.
- **Stdout**: One JSON line on completion (`{"ok": true, ...}`).
- **Stderr**: JSON-line progress events (`{"event": "start"|"progress"|"done", ...}`).
- **Fast reads**: Direct `rusqlite` queries on `sm_data/index.db` for listing sources/speakers.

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
  ui/
    mod.rs         — Root render(): vertical layout (status | main | keyhint | progress)
                     — Horizontal split: 30% left (sentences), 70% right (attempt)
                     — Overlays: modals, confirm, input, flash
    theme.rs       — Color constants (BG=Black, FG=White, ACCENT=Cyan, etc.) and style helpers
    status.rs      — Top bar: project name, counts, lambda params (right-aligned)
    keyhint.rs     — Bottom bar: a:add e:edit d:del r:run p:preview F2:srcs ...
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
- **Sentence**: uuid id, text, speaker_label, optional target_speaker_label, Vec<Attempt>, selected_attempt_idx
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

## Focus Model

- `Focus::Sentences` — sentence list is active (Tab switches to Attempt)
- `Focus::Attempt` — attempt details are active (Tab/ShiftTab switches to Sentences)
- Modals: Sources (F2), Speakers (F3), Params (F4), Export (F5), Help (F1)
- Esc always means "go back" (close modal, cancel input, dismiss confirm)
- Text input mode preempts all other key handling

## Keybinding Dispatch Chain

`key_to_action()` dispatches in this priority:
1. `global_key()` — Esc, F1–F5, Ctrl+Q/S/O/N
2. If text input active → `input_key()` (only Enter/Noop)
3. If mpv active → `mpv_key()` (Space/Stop/Seek/Volume)
4. If modal open → `modal_key()` (modal-specific bindings)
5. If focus is Sentences/Attempt → respective key function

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
- Controlled via JSON commands over Unix socket.
- Supports play_segment (--start --length) for span preview.
- `is_alive()` checks `child.try_wait()`; dead players are cleaned up in main loop.
- `Drop` impl sends quit command and cleans up socket file.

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
