//! Archives opened like folders. v0.1: ZIP (list + extract one entry) and 7z (list).
//! RAR is left out on purpose: see docs/SPEC.md.

use serde::Serialize;
use std::fs::File;
use std::io;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct ArchEntry {
    /// Path inside the archive, always with '/', no leading slash, no trailing slash.
    pub path: String,
    pub is_dir: bool,
    pub size: u64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Kind {
    Zip,
    SevenZ,
}

pub fn kind_of(path: &Path) -> Option<Kind> {
    let ext = path.extension()?.to_string_lossy().to_lowercase();
    match ext.as_str() {
        "zip" | "jar" | "docx" | "xlsx" | "pptx" | "epub" => Some(Kind::Zip),
        "7z" => Some(Kind::SevenZ),
        _ => None,
    }
}

fn norm(p: &str) -> String {
    p.replace('\\', "/").trim_matches('/').to_string()
}

/// Lists every entry, adding the folders that only appear as path prefixes.
pub fn list(path: &Path) -> Result<Vec<ArchEntry>, String> {
    let mut out = match kind_of(path).ok_or("not an archive")? {
        Kind::Zip => list_zip(path).map_err(|e| e.to_string())?,
        Kind::SevenZ => list_7z(path)?,
    };
    let mut seen: std::collections::HashSet<String> =
        out.iter().filter(|e| e.is_dir).map(|e| e.path.clone()).collect();
    let mut extra = Vec::new();
    for e in &out {
        let mut p = e.path.as_str();
        while let Some(i) = p.rfind('/') {
            p = &p[..i];
            if seen.insert(p.to_string()) {
                extra.push(ArchEntry { path: p.to_string(), is_dir: true, size: 0 });
            }
        }
    }
    out.extend(extra);
    out.retain(|e| !e.path.is_empty());
    Ok(out)
}

fn list_zip(path: &Path) -> zip::result::ZipResult<Vec<ArchEntry>> {
    let mut z = zip::ZipArchive::new(File::open(path)?)?;
    let mut out = Vec::with_capacity(z.len());
    for i in 0..z.len() {
        let f = z.by_index_raw(i)?;
        out.push(ArchEntry { path: norm(f.name()), is_dir: f.is_dir(), size: f.size() });
    }
    Ok(out)
}

fn list_7z(path: &Path) -> Result<Vec<ArchEntry>, String> {
    let r = sevenz_rust::SevenZReader::open(path, sevenz_rust::Password::empty()).map_err(|e| e.to_string())?;
    Ok(r.archive()
        .files
        .iter()
        .map(|f| ArchEntry { path: norm(f.name()), is_dir: f.is_directory(), size: f.size() })
        .collect())
}

/// Entries directly inside `dir` ("" is the top level).
pub fn children<'a>(all: &'a [ArchEntry], dir: &str) -> Vec<&'a ArchEntry> {
    let dir = norm(dir);
    all.iter()
        .filter(|e| match e.path.rsplit_once('/') {
            Some((parent, _)) => parent == dir,
            None => dir.is_empty(),
        })
        .collect()
}

/// Extracts one ZIP entry into `out_dir`, refusing names that climb out of it.
pub fn extract_zip_entry(archive: &Path, inner: &str, out_dir: &Path) -> Result<PathBuf, String> {
    let mut z = zip::ZipArchive::new(File::open(archive).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    let mut f = z.by_name(inner).map_err(|e| e.to_string())?;
    let rel = f.enclosed_name().ok_or("unsafe entry name")?;
    let dest = out_dir.join(rel);
    if let Some(p) = dest.parent() {
        std::fs::create_dir_all(p).map_err(|e| e.to_string())?;
    }
    let mut w = File::create(&dest).map_err(|e| e.to_string())?;
    io::copy(&mut f, &mut w).map_err(|e| e.to_string())?;
    Ok(dest)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn make_zip(dir: &Path) -> PathBuf {
        let p = dir.join("t.zip");
        let mut w = zip::ZipWriter::new(File::create(&p).unwrap());
        let o = zip::write::SimpleFileOptions::default();
        w.start_file("docs/a/readme.txt", o).unwrap();
        w.write_all(b"hello").unwrap();
        w.start_file("top.txt", o).unwrap();
        w.write_all(b"x").unwrap();
        w.finish().unwrap();
        p
    }

    #[test]
    fn zip_lists_with_implied_folders() {
        let d = tempfile::tempdir().unwrap();
        let z = make_zip(d.path());
        let all = list(&z).unwrap();
        let top: Vec<_> = children(&all, "").iter().map(|e| e.path.clone()).collect();
        assert!(top.contains(&"docs".to_string()) && top.contains(&"top.txt".to_string()));
        assert_eq!(children(&all, "docs/a")[0].size, 5);
    }

    #[test]
    fn zip_extracts_one_entry() {
        let d = tempfile::tempdir().unwrap();
        let z = make_zip(d.path());
        let out = extract_zip_entry(&z, "docs/a/readme.txt", &d.path().join("out")).unwrap();
        assert_eq!(std::fs::read(out).unwrap(), b"hello");
    }

    #[test]
    fn kinds() {
        assert_eq!(kind_of(Path::new("a.ZIP")), Some(Kind::Zip));
        assert_eq!(kind_of(Path::new("a.7z")), Some(Kind::SevenZ));
        assert_eq!(kind_of(Path::new("a.rar")), None);
    }
}
