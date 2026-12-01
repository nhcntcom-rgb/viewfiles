# viewfiles

A file manager for Windows and macOS that never waits on the disk. Written in Rust and Tauri 2 by NTCOM.

- **Never freezes**: folders are read on a worker thread and drawn as a virtual list, so a slow NAS share or a folder of 100,000 files keeps the window responsive.
- **Instant name search**: a name index of your folders, kept current by a folder watcher (Ctrl+F).
- **Space to preview** images, PDF, video, audio, text and the contents of archives.
- **ZIP and 7z open like folders.**
- No account, nothing sent anywhere. MIT licensed.

Status: v0.1, early. See [docs/SPEC.md](docs/SPEC.md) for what is in and what comes next.

## Keyboard

| Keys | Action |
|---|---|
| Ctrl+L | Address bar |
| Ctrl+F | Search names |
| Space | Preview (arrows move, Esc closes) |
| Enter / double-click | Open |
| Backspace, Alt+↑ | Up one folder |
| Alt+← | Back |
| Ctrl+H | Show hidden items |

## Build

```bash
npm install
cargo test -p vf-core
npx tauri build
```

## Credits

Inspired by [rustyfiles](https://github.com/gelenmedya/rustyfiles); viewfiles is a clean-room implementation, see [docs/CLEANROOM.md](docs/CLEANROOM.md).
