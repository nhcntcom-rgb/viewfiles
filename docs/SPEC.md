# viewfiles scope

## v0.1 (this commit)

1. Listing never blocks the window: worker thread, batches, cancel on navigation.
2. Name index of the home folder (or `index_roots` in settings), searched as you type, updated by a folder watcher.
3. Space: quick look at images, PDF, audio, video, text and archive contents; arrows move while it is open.
4. ZIP and 7z open like folders; a file inside a ZIP opens with its default app (extracted to the temp folder).
5. Sidebar: drives / volumes, home, pinned folders (NAS shares). Hidden files on Ctrl+H.

## Next

- v0.2: send files on the LAN with the OpenSend / LocalSend protocol (shared with NTCOM's OpenSend), tabs, dual pane, copy/move with progress and undo.
- v0.3: NTFS change journal so a restart does not walk the drive again; folder sizes on demand; extracting from 7z.
- Updates: same as viewshot (signed release, SHA-256 and signature check), off by default.

## Left out on purpose

- RAR: the common decoder (unRAR) has its own non-free license; not shipped.
- Replacing Explorer as the default file manager and other apps' Open/Save dialogs: too invasive for v0.x.
- Telemetry of any kind.
