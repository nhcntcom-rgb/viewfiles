# Clean-room notes

viewfiles is an independent implementation (Windows and macOS, Tauri 2: Rust + plain HTML/JS).
It shares no code with [rustyfiles](https://github.com/gelenmedya/rustyfiles) (Rust + GPUI, MIT).

## What was used as the specification

Only public, user-facing behaviour described in rustyfiles' `README.md` (revision `7bf2a7c`, 2026-12-01):

- the promise that listing never waits on the disk (work off the window's thread),
- a name index of chosen folders, kept current by a folder watcher, skipping caches, `node_modules` and `.git`,
- a preview on Space, archives that open like folders,
- the keyboard table (Ctrl+L, Ctrl+F, Ctrl+H, Space, Alt+arrows).

## What was not used

- No file under `crates/`, `macos/`, `vendor/`, `tools/`, `scripts/` or `packaging/` was read or translated.
- No icon, image, string, translation, theme or name was copied. The icon is NTCOM's own drawing.
- No benchmark number from their README is claimed for viewfiles.

## How it maps to each system

| Behaviour | Implementation |
| --- | --- |
| Listing off the UI thread | `std::fs::read_dir` on a worker thread, batches of 2,000 sent as Tauri events, older requests cancelled |
| Long lists | virtual list in the webview: only the rows on screen are in the DOM |
| Name index | `vf-core::index`: one node per name with a parent link, folders mapped to nodes, `notify` watcher, per-folder diff |
| Space preview | webview draws images, PDF, audio, video from the file (asset protocol); text read in Rust (first 256 KB) |
| Archives | `zip` crate (list + open one entry), `sevenz-rust` (list) |
| Settings | one JSON file in the user config folder |

The upstream MIT license does not apply to this code base because nothing was copied; rustyfiles is credited as the inspiration.
