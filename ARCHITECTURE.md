# SM-TUI Architecture

## Overview

SM-TUI is a Rust TUI (ratatui + crossterm) that wraps the Sentence Mixing 2
Python CLI (`sm/`) as its backend. It provides an interactive interface for
building video projects with multiple sources, speakers, and sentences.

## Backend Communication

The TUI calls the Python CLI as subprocesses using `--json` mode:

- **Stdout**: single JSON result (`{"ok": true, ...}`)
- **Stderr**: JSON-line progress events (`{"event": "start", "step": "synth", ...}`)
- **Invocation**: `uv run python -m sm.cli <subcommand> ...` from the backend path.

Fast read-only queries (listing sources, speakers) use `rusqlite` to open
`sm_data/index.db` directly.

## Concurrency: Channel-Based, Zero Blocking

```
┌── Main Thread (ratatui event loop) ──────────────┐
│  loop {                                           │
│    crossterm::poll(10ms) → handle keys            │
│    event_rx.try_recv()   → drain backend events   │
│    update app state                                │
│    terminal.draw(render)                          │
│  }                                                │
│        │ send BackendCmd                          │
│        ▼                                          │
│  ┌─── cmd_tx (mpsc::unbounded) ───┐               │
└────────────────────────────────────┘               │
                                                     │
┌── Background Thread (tokio) ──────────────────────┐│
│  async {                                          ││
│    cmd_rx.recv() → spawn Python subprocess        ││
│    read stderr line-by-line (async)               ││
│    event_tx.send(Progress) for each line           ││
│    await completion                               ││
│    event_tx.send(Done / Error)                    ││
│  }                                                ││
└───────────────────────────────────────────────────┘│
```

Two mpsc channels:
- `cmd_tx (Sender<BackendCmd>)` — UI sends work to background
- `event_rx (Receiver<BackendEvent>)` — UI polls for progress & completion

## App-Level Consistency

Three mechanisms guarantee zero corruption on cancel/restart:

1. **`.tmp` + `rename`** in Python backend — atomic writes for cache outputs.
   If killed, `.tmp` is partial but unread. Target file is either complete or absent.

2. **`verify_cache_files()`** on Rust side — on project load and before reusing
   cached artifacts, downgrades statuses if files are missing or corrupt.

3. **Cancel → status reset** — when user edits a sentence during pipeline,
   kill the subprocess, reset all step statuses to `not_started`.
   The background task may still complete (race), but its result is discarded
   if sentence_id/attempt_id no longer match.

## Project File (`project.sm2.json`)

Self-contained per-project directory. Each project has its own `sm_data/`.

```jsonc
{
  "version": 1,
  "name": "My Video",
  "backend_path": "/home/user/dev/sm2",   // optional, can use env var
  "global_params": {
    "lambda_dur": 0.1, "lambda_cut": 0.02, "lambda_contiguity": 0.01,
    "n_candidates": 5, "keep_candidates": 5, "crossfade_ms": 7
  },
  "sources": [{ "source_id": 1, "label": "interview_p1", "speaker_id": 1,
    "path": "sm_data/sources/...", "duration_ms": 180000,
    "video_path": null, "indexed": true, "diarized": false }],
  "speakers": [{ "speaker_id": 1, "label": "nicolas",
    "ref_wav_path": "sm_data/clones/nicolas_ref.wav" }],
  "sentences": [{
    "id": "s1", "text": "Bonjour tout le monde",
    "speaker_label": "nicolas", "target_speaker_label": null,
    "attempts": [{
      "id": "a1", "tts_wav": "...", "candidate_index": 0,
      "plan_path": "...", "output_wav": "...",
      "lambda_dur": 0.1, "lambda_cut": 0.02, "lambda_contiguity": 0.01,
      "n_candidates": 5, "keep_candidates": 5,
      "candidates": [{"index": 0, "path": "...", "cer": 0.03, "duration_s": 2.35}],
      "status": {"synth": "done", "match": "done", "render": "done"},
      "error": null,
      "metrics": {"coverage": 0.98, "silence_ratio": 0.04, "wer": 0.03,
        "speaker_cos": 0.91, "tts_cos": 0.95, "boundary_disc": 0.02,
        "n_spans": 4, "out_dur_s": 2.4},
      "selected": true
    }],
    "selected_attempt_idx": 0
  }]
}
```

## TUI Layout

```
┌────────────────────────────────────────────────────────┐
│ project-name  src:3  spk:2  sents:5  λ d=0.1 c=0.02  │ ← status bar (Length 1)
├──────────────┬─────────────────────────────────────────┤
│  SENTENCES   │  ATTEMPT DETAILS                        │ ← Fill(1), horizontal 30/70
│  (left 30%)  │  (right 70%)                            │
│              │  - Sentence text + speaker              │
│              │  - TTS candidate list                   │
│              │  - Span timeline + span list            │
│              │  - Metrics block                        │
│              │  - Action buttons                       │
├──────────────┴─────────────────────────────────────────┤
│ a:add e:edit d:del r:run p:preview F2:src ... ^Q:quit │ ← keybind bar (Length 1)
│ ▶ synth candidate 3/5  [████████░░░░]  (8s)           │ ← progress (Length 1, conditional)
└────────────────────────────────────────────────────────┘
```

## Views & Modals

| View | Key | Widgets |
|------|-----|---------|
| Status bar (top) | — | `Paragraph` |
| Sentence list (left) | focus | `List` + `ListState` |
| Attempt details (right) | focus | `Paragraph`, `SpanTimeline`, `List` (candidates) |
| Source manager | `F2` | Overlay modal: `Clear` + `List` with actions |
| Speaker manager | `F3` | Overlay modal: `Clear` + `List` with actions |
| Parameter editor | `F4` | Overlay modal: `Clear` + editable fields |
| Export / concat | `F5` | Overlay modal: `Clear` + sentence checklist |
| Help | `F1` | Overlay modal: `Clear` + keybinding table |
| Text input | auto | Full-width prompt at bottom |
| Confirm dialog | auto | Centered yes/no box |
| Progress bar | auto | Bottom `Gauge` widget |
| Flash notification | auto | Top-center ephemeral message |

## Keybinding Reference

### Global

| Key | Action |
|-----|--------|
| `Ctrl+Q` | Quit |
| `Ctrl+S` | Save project |
| `Ctrl+O` | Open project |
| `Ctrl+N` | New project |
| `F1` | Help |
| `F2` | Source manager |
| `F3` | Speaker manager |
| `F4` | Parameter editor |
| `F5` | Export / final render |
| `Esc` | Close modal / cancel / go back |

### Sentence List (focus)

| Key | Action |
|-----|--------|
| `j`/`↓` | Down |
| `k`/`↑` | Up |
| `g` | Top |
| `G` | Bottom |
| `a` | Add sentence |
| `e` | Edit sentence |
| `d` | Delete sentence |
| `Ctrl+j`/`Ctrl+↓` | Move down |
| `Ctrl+k`/`Ctrl+↑` | Move up |
| `Enter` | Select |
| `Tab` | Switch focus |
| `r` | Run pipeline on selected |
| `Shift+R` | Run pipeline on all |
| `p` | Preview output |

### Attempt Details (focus)

| Key | Action |
|-----|--------|
| `j`/`↓` | Scroll down |
| `k`/`↑` | Scroll up |
| `n` | New attempt |
| `←`/`→` | Switch attempt |
| `s` | Set as selected |
| `x` | Delete attempt |
| `p` | Preview output |
| `1`–`9` | Select span N |
| `Shift+P` | Preview selected span |
| `e` | Edit sentence text |

### Playback (when mpv active)

| Key | Action |
|-----|--------|
| `Space` | Toggle pause/play |
| `s` | Stop |
| `←`/`→` | Seek ±5s |
| `Shift+←`/`→` | Seek ±1s |
| `↑`/`↓` | Volume ±5 |

### Source Manager (modal, F2)

| Key | Action |
|-----|--------|
| `j`/`↓` | Navigate |
| `k`/`↑` | Navigate |
| `a` | Add source (file path or URL) |
| `d` | Delete source |
| `r` | Rename |
| `s` | Assign speaker |
| `i` | Index |
| `Shift+D` | Diarize |

### Speaker Manager (modal, F3)

| Key | Action |
|-----|--------|
| `j`/`↓` | Navigate |
| `k`/`↑` | Navigate |
| `a` | Add speaker |
| `c` | Clone voice |
| `d` | Delete speaker |

### Parameter Editor (modal, F4)

| Key | Action |
|-----|--------|
| `j`/`↓` | Next param |
| `k`/`↑` | Prev param |
| `←`/`→` | Decrease / increase |
| `r` | Reset defaults |
| `Enter` | Apply |

## Source Layout

```
src/
  main.rs            — CLI args, tokio rt, ratatui::run, event loop
  config.rs          — Backend path resolution, config.toml
  action.rs          — Action enum (all keybindings map to Action)
  app.rs             — App state + dispatch + backend event handling
  project.rs         — Project model (serde) + load/save
  backend.rs         — Async Python subprocess via tokio
  db.rs              — Direct rusqlite reads on sm_data/index.db
  player.rs          — mpv IPC for audio/video control
  ui/
    mod.rs           — Root render(): layout + dispatch to panels
    theme.rs         — Color/style constants
    status.rs        — Top bar
    keyhint.rs       — Bottom keybinding bar
    progress.rs      — Progress gauge during backend ops
    flash.rs         — Ephemeral notifications
    sentences.rs     — Left panel: sentence list
    attempt.rs       — Right panel: attempt details
    timeline.rs      — Span timeline bar widget
    modals.rs        — Modal stack routing
    input.rs         — Text input prompt
    confirm.rs       — Yes/No dialog
    sources.rs       — Source manager modal
    speakers.rs      — Speaker manager modal
    params.rs        — Parameter editor modal
    export.rs        — Final render modal
    help.rs          — Keybinding reference
  widgets/
    mod.rs
    scroll.rs        — Scrollable list helper
```

## Dependencies (Cargo.toml)

- ratatui 0.30 (TUI framework)
- crossterm 0.29 (terminal backend + event handling)
- tokio 1 (async runtime for background tasks)
- serde 1 + serde_json (project file serialization)
- rusqlite 0.31 bundled (direct SQLite reads)
- clap 4 derive (CLI args)
- dirs 5 (config directory resolution)
- uuid 1 v4 (sentence/attempt IDs)
- tempfile 3 (temporary files in tests)

## mpv Audio Playback

- Spawn: `mpv --no-video --input-ipc-server=/tmp/sm-tui-mpv-<pid> <file>`
- Control: JSON commands via Unix socket
- No ffmpeg for span preview — use `mpv --start=X --length=Y`
- On quit: SIGTERM mpv + clean up socket

## Backend Change Needed

One modification to `sm/cli.py` + `sm/query.py`:
- `sm synth --keep N` (int): keep top N candidates by CER instead of deleting losers
- JSON output gains `candidates` array: `[{path, cer, duration_s}]`

## Implementation Phases

1. Skeleton: main.rs, config.rs, action.rs, empty app.rs — terminal init, event loop
2. Project model: project.rs — serde model + load/save
3. Backend + DB: backend.rs, db.rs — async subprocess, SQLite reads
4. UI layout: ui/mod.rs, theme.rs, status.rs — root layout, colors
5. Sentence editor: ui/sentences.rs, ui/input.rs — list + text input
6. Source/Speaker modals: modals.rs, sources.rs, speakers.rs
7. Pipeline execution: wire app.rs → backend.rs calls
8. Attempt details + timeline: attempt.rs, timeline.rs
9. Audio playback: player.rs
10. Export + params: export.rs, params.rs
11. Polish: flash.rs, help.rs, keyhint.rs, confirm.rs
