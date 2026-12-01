//! Folder listing that never blocks the UI: the caller runs it on a worker thread and
//! receives entries in batches through a callback.

use serde::Serialize;
use std::fs;
use std::path::Path;
use std::time::UNIX_EPOCH;

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Entry {
    pub name: String,
    pub path: String,
    pub is_dir: bool,
    pub size: u64,
    /// Seconds since 1970, 0 when unknown.
    pub modified: u64,
    pub hidden: bool,
}

pub fn entry_of(path: &Path) -> Option<Entry> {
    let name = path.file_name()?.to_string_lossy().into_owned();
    // symlink_metadata first: a broken link still lists.
    let md = fs::metadata(path).or_else(|_| fs::symlink_metadata(path)).ok()?;
    let modified = md
        .modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0);
    Some(Entry {
        hidden: is_hidden(&name, &md),
        name,
        path: path.to_string_lossy().into_owned(),
        is_dir: md.is_dir(),
        size: if md.is_dir() { 0 } else { md.len() },
        modified,
    })
}

#[cfg(windows)]
fn is_hidden(name: &str, md: &fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    const FILE_ATTRIBUTE_HIDDEN: u32 = 0x2;
    name.starts_with('.') || md.file_attributes() & FILE_ATTRIBUTE_HIDDEN != 0
}

#[cfg(not(windows))]
fn is_hidden(name: &str, _md: &fs::Metadata) -> bool {
    name.starts_with('.')
}

/// Lists `dir`, calling `on_batch` every `batch` entries and once more at the end
/// (possibly with an empty batch). Returns the number of entries, or the I/O error text.
/// `cancelled` is polled between entries so a newer request can stop an old one.
pub fn list_dir(
    dir: &Path,
    batch: usize,
    cancelled: &dyn Fn() -> bool,
    on_batch: &mut dyn FnMut(Vec<Entry>, bool),
) -> Result<usize, String> {
    let rd = fs::read_dir(dir).map_err(|e| e.to_string())?;
    let mut buf = Vec::with_capacity(batch);
    let mut n = 0;
    for item in rd {
        if cancelled() {
            return Ok(n);
        }
        let Ok(item) = item else { continue };
        if let Some(e) = entry_of(&item.path()) {
            buf.push(e);
            n += 1;
            if buf.len() >= batch {
                on_batch(std::mem::take(&mut buf), false);
            }
        }
    }
    on_batch(buf, true);
    Ok(n)
}

/// Roots shown in the sidebar: drives on Windows, / , home and /Volumes on macOS.
pub fn roots() -> Vec<String> {
    let mut out = Vec::new();
    #[cfg(windows)]
    for c in b'A'..=b'Z' {
        let p = format!("{}:\\", c as char);
        if Path::new(&p).exists() {
            out.push(p);
        }
    }
    #[cfg(not(windows))]
    {
        out.push("/".into());
        if let Ok(rd) = fs::read_dir("/Volumes") {
            for e in rd.flatten() {
                out.push(e.path().to_string_lossy().into_owned());
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_in_batches() {
        let d = tempfile::tempdir().unwrap();
        for i in 0..25 {
            fs::write(d.path().join(format!("f{i}.txt")), b"x").unwrap();
        }
        fs::create_dir(d.path().join("sub")).unwrap();
        let mut batches = Vec::new();
        let n = list_dir(d.path(), 10, &|| false, &mut |b, done| batches.push((b.len(), done))).unwrap();
        assert_eq!(n, 26);
        assert_eq!(batches, vec![(10, false), (10, false), (6, true)]);
    }

    #[test]
    fn cancel_stops_early() {
        let d = tempfile::tempdir().unwrap();
        for i in 0..5 {
            fs::write(d.path().join(format!("{i}")), b"").unwrap();
        }
        let n = list_dir(d.path(), 2, &|| true, &mut |_, _| {}).unwrap();
        assert_eq!(n, 0);
    }

    #[test]
    fn missing_dir_is_an_error() {
        assert!(list_dir(Path::new("/no/such/dir/xyz"), 10, &|| false, &mut |_, _| {}).is_err());
    }
}
