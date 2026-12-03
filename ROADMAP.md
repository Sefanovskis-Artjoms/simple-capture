# simple-capture — Roadmap

Flat checklist. `[x]` = done · `👉` = current step (only one).  
Append new items at the bottom when the list is finished. Edit items in place if the plan changes.  
Requirements → `AGENTS.md` (local). Module map → `MODULES.md`.

## Phase 0–1 foundation

- [x] Create repo, Rust hello world, AGENTS.md spec
- [x] Background process + system tray (Open settings / Quit)
- [x] Settings window (egui) with hotkey fields, validate on blur, Save / Cancel / Reset
- [x] Persist settings to disk (`settings.json`)
- [x] Settings window uses app icon on the taskbar

## Simple captures

- [x] Active monitor capture → clipboard (`Ctrl+Shift+F2`)
- [x] All monitors capture → clipboard, stitched (`Ctrl+Shift+F3`)
- [x] Capture success flash (feature `flash`)

## Region capture (feature `region`)

- [x] Region hotkey (`Ctrl+Shift+F5`) — Flameshot-style flow only
- [x] Freeze overlay (static dimmed snapshot, always-on-top)
- [x] Esc cancels region session
- [x] Region drag selection rectangle
- [x] Selection punch-through (undimmed inside rect)
- [x] Stay on overlay after select; `Ctrl+C` copies and closes

## Drawing (feature `drawing`)

- [x] Desktop-space interactive rectangles (move / resize)
- [x] Selection adjust does not move drawings
- [x] Crop clips drawings into selection on `Ctrl+C`
- [x] Pointer / Rectangle tool palette (pressed-in active style, draggable)
- [x] `Ctrl+Z` undo

## Mode settings

- [x] Start with Windows (HKCU Run / Task Manager Startup)

## Modular architecture

- [x] Cargo features: `flash`, `region`, `drawing` (optional unused `editor`)
- [x] Folder modules under `src/` (see `MODULES.md`)

## Selection polish

- [x] Flameshot-style move / resize handles after select

## Next

- 👉 [ ] Manual smoke-test on Windows (all hotkeys + region flow)
- [ ] Functional vision backlog → [`BACKLOG.md`](BACKLOG.md) (circle, width, colour, fill, rotate, picker, N-gon)
- [ ] Linux adapters (Phase 5) — when requested
