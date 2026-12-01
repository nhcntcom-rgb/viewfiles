//! Name index: every file and folder name under a set of roots, kept in memory and
//! answered without touching the disk. A folder watcher (notify) tells which folders
//! changed; only those are read again (`refresh_dir`).

use crate::SKIP_DIRS;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

const NONE: u32 = u32::MAX;

/// The folder watcher type returned by [`watch`]; keep it alive.
pub type Watcher = notify::RecommendedWatcher;

struct Node {
    /// File name; for a root node, the full root path.
    name: Box<str>,
    lower: Box<str>,
    parent: u32,
    is_dir: bool,
    alive: bool,
}

#[derive(Default)]
pub struct NameIndex {
    nodes: Vec<Node>,
    children: HashMap<u32, Vec<u32>>,
    dirs: HashMap<PathBuf, u32>,
    roots: Vec<u32>,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct Hit {
    pub name: String,
    pub path: String,
    pub is_dir: bool,
}

fn skip(name: &str) -> bool {
    SKIP_DIRS.iter().any(|s| s.eq_ignore_ascii_case(name))
}

impl NameIndex {
    pub fn new() -> Self {
        Self::default()
    }

    /// Number of live entries (roots included).
    pub fn len(&self) -> usize {
        self.nodes.iter().filter(|n| n.alive).count()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn roots(&self) -> Vec<PathBuf> {
        self.roots.iter().map(|&r| PathBuf::from(&*self.nodes[r as usize].name)).collect()
    }

    fn push(&mut self, name: &str, parent: u32, is_dir: bool) -> u32 {
        let id = self.nodes.len() as u32;
        self.nodes.push(Node {
            name: name.into(),
            lower: name.to_lowercase().into(),
            parent,
            is_dir,
            alive: true,
        });
        if parent != NONE {
            self.children.entry(parent).or_default().push(id);
        }
        id
    }

    /// Adds a root and walks it. Returns the number of entries added.
    pub fn add_root(&mut self, root: &Path) -> usize {
        if self.dirs.contains_key(root) {
            return 0;
        }
        let before = self.nodes.len();
        let id = self.push(&root.to_string_lossy(), NONE, true);
        self.dirs.insert(root.to_path_buf(), id);
        self.roots.push(id);
        self.walk_into(root, id);
        self.nodes.len() - before
    }

    /// Reads `dir` recursively below node `id` (iterative, no recursion limit).
    fn walk_into(&mut self, dir: &Path, id: u32) {
        let mut stack = vec![(dir.to_path_buf(), id)];
        while let Some((d, pid)) = stack.pop() {
            let Ok(rd) = fs::read_dir(&d) else { continue };
            for e in rd.flatten() {
                let name = e.file_name().to_string_lossy().into_owned();
                // file_type does not follow links: junctions and symlinked folders are not walked.
                let is_dir = e.file_type().map(|t| t.is_dir()).unwrap_or(false);
                if is_dir && skip(&name) {
                    continue;
                }
                let cid = self.push(&name, pid, is_dir);
                if is_dir {
                    let p = d.join(&name);
                    self.dirs.insert(p.clone(), cid);
                    stack.push((p, cid));
                }
            }
        }
    }

    fn kill(&mut self, id: u32) {
        let mut stack = vec![id];
        while let Some(i) = stack.pop() {
            let n = &mut self.nodes[i as usize];
            if !n.alive {
                continue;
            }
            n.alive = false;
            if n.is_dir {
                let p = self.path_of(i);
                self.dirs.remove(&p);
                if let Some(ch) = self.children.remove(&i) {
                    stack.extend(ch);
                }
            }
        }
    }

    pub fn path_of(&self, mut id: u32) -> PathBuf {
        let mut parts = Vec::new();
        while id != NONE {
            let n = &self.nodes[id as usize];
            parts.push(&*n.name);
            id = n.parent;
        }
        let mut p = PathBuf::from(parts.pop().unwrap_or_default());
        for part in parts.into_iter().rev() {
            p.push(part);
        }
        p
    }

    /// Re-reads one folder the watcher reported: drops names that are gone, walks new
    /// ones. Unknown folders fall back to the nearest indexed ancestor.
    pub fn refresh_dir(&mut self, dir: &Path) {
        let mut d = dir.to_path_buf();
        let id = loop {
            if let Some(&id) = self.dirs.get(&d) {
                break id;
            }
            if !d.pop() {
                return;
            }
        };
        let current: HashMap<String, bool> = match fs::read_dir(&d) {
            Ok(rd) => rd
                .flatten()
                .map(|e| {
                    let dir = e.file_type().map(|t| t.is_dir()).unwrap_or(false);
                    (e.file_name().to_string_lossy().into_owned(), dir)
                })
                .collect(),
            Err(_) => {
                if !self.roots.contains(&id) {
                    self.kill(id);
                }
                return;
            }
        };
        let kids = self.children.get(&id).cloned().unwrap_or_default();
        let mut known = HashSet::new();
        for k in kids {
            let n = &self.nodes[k as usize];
            if !n.alive {
                continue;
            }
            match current.get(&*n.name) {
                Some(&is_dir) if is_dir == n.is_dir => {
                    known.insert(n.name.to_string());
                }
                _ => self.kill(k),
            }
        }
        if let Some(ch) = self.children.get_mut(&id) {
            let nodes = &self.nodes;
            ch.retain(|&k| nodes[k as usize].alive);
        }
        for (name, is_dir) in current {
            if known.contains(&name) || (is_dir && skip(&name)) {
                continue;
            }
            let cid = self.push(&name, id, is_dir);
            if is_dir {
                let p = d.join(&name);
                self.dirs.insert(p.clone(), cid);
                self.walk_into(&p, cid);
            }
        }
    }

    /// Every whitespace-separated term must appear in the name (case-insensitive).
    /// Folders first, then shorter names, at most `limit` hits.
    pub fn search(&self, query: &str, limit: usize) -> Vec<Hit> {
        let terms: Vec<String> = query.split_whitespace().map(|t| t.to_lowercase()).collect();
        if terms.is_empty() {
            return Vec::new();
        }
        let mut ids: Vec<u32> = self
            .nodes
            .iter()
            .enumerate()
            .filter(|(_, n)| n.alive && n.parent != NONE && terms.iter().all(|t| n.lower.contains(t.as_str())))
            .map(|(i, _)| i as u32)
            .take(limit.saturating_mul(4))
            .collect();
        ids.sort_by_key(|&i| {
            let n = &self.nodes[i as usize];
            (!n.is_dir, n.name.len())
        });
        ids.truncate(limit);
        ids.into_iter()
            .map(|i| Hit {
                name: self.nodes[i as usize].name.to_string(),
                path: self.path_of(i).to_string_lossy().into_owned(),
                is_dir: self.nodes[i as usize].is_dir,
            })
            .collect()
    }
}

/// Watches the roots recursively and calls `on_dirs` with the set of changed folders,
/// at most once every `debounce`. Keep the returned watcher alive.
pub fn watch(
    roots: &[PathBuf],
    debounce: std::time::Duration,
    on_dirs: impl Fn(Vec<PathBuf>) + Send + 'static,
) -> notify::Result<notify::RecommendedWatcher> {
    use notify::{RecursiveMode, Watcher};
    use std::sync::mpsc;
    let (tx, rx) = mpsc::channel::<PathBuf>();
    let mut w = notify::recommended_watcher(move |res: notify::Result<notify::Event>| {
        if let Ok(ev) = res {
            for p in ev.paths {
                let dir = p.parent().map(Path::to_path_buf).unwrap_or(p);
                let _ = tx.send(dir);
            }
        }
    })?;
    for r in roots {
        let _ = w.watch(r, RecursiveMode::Recursive);
    }
    std::thread::spawn(move || {
        while let Ok(first) = rx.recv() {
            let mut set = HashSet::from([first]);
            let until = std::time::Instant::now() + debounce;
            while let Some(left) = until.checked_duration_since(std::time::Instant::now()) {
                match rx.recv_timeout(left) {
                    Ok(p) => {
                        set.insert(p);
                    }
                    Err(mpsc::RecvTimeoutError::Timeout) => break,
                    Err(mpsc::RecvTimeoutError::Disconnected) => return,
                }
            }
            on_dirs(set.into_iter().collect());
        }
    });
    Ok(w)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tree() -> tempfile::TempDir {
        let d = tempfile::tempdir().unwrap();
        fs::create_dir_all(d.path().join("Projects/Bao gia")).unwrap();
        fs::create_dir_all(d.path().join("node_modules/pkg")).unwrap();
        fs::write(d.path().join("Projects/Bao gia/BaoGia_Cisco.xlsx"), b"").unwrap();
        fs::write(d.path().join("Projects/hop-dong.docx"), b"").unwrap();
        fs::write(d.path().join("node_modules/pkg/baogia.js"), b"").unwrap();
        d
    }

    #[test]
    fn finds_by_terms_and_skips_node_modules() {
        let d = tree();
        let mut ix = NameIndex::new();
        ix.add_root(d.path());
        let hits = ix.search("baogia", 10);
        assert_eq!(hits.len(), 1);
        assert!(hits[0].path.ends_with("BaoGia_Cisco.xlsx"));
        assert_eq!(ix.search("bao CISCO", 10).len(), 1);
        assert_eq!(ix.search("bao", 10)[0].name, "Bao gia"); // folders first
        assert!(ix.search("  ", 10).is_empty());
    }

    #[test]
    fn refresh_adds_and_removes() {
        let d = tree();
        let mut ix = NameIndex::new();
        ix.add_root(d.path());
        let n0 = ix.len();
        fs::remove_file(d.path().join("Projects/hop-dong.docx")).unwrap();
        fs::create_dir(d.path().join("Projects/Moi")).unwrap();
        fs::write(d.path().join("Projects/Moi/hop-dong-2.docx"), b"").unwrap();
        ix.refresh_dir(&d.path().join("Projects"));
        assert!(ix.search("hop-dong.docx", 10).is_empty());
        let hits = ix.search("hop-dong-2", 10);
        assert_eq!(hits.len(), 1);
        assert_eq!(PathBuf::from(&hits[0].path), d.path().join("Projects/Moi/hop-dong-2.docx"));
        assert_eq!(ix.len(), n0 + 1);
    }

    #[test]
    fn removed_folder_drops_its_subtree() {
        let d = tree();
        let mut ix = NameIndex::new();
        ix.add_root(d.path());
        fs::remove_dir_all(d.path().join("Projects/Bao gia")).unwrap();
        ix.refresh_dir(&d.path().join("Projects/Bao gia"));
        assert!(ix.search("cisco", 10).is_empty());
        assert!(ix.search("bao", 10).is_empty());
    }
}
