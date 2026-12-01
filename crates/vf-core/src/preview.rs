//! What the Space preview shows for a file. Images, PDF, audio and video are drawn by the
//! webview from the file itself; this module only decides the kind and reads text.

use serde::Serialize;
use std::io::Read;
use std::path::Path;

pub const TEXT_LIMIT: usize = 256 * 1024;

#[derive(Debug, Serialize, PartialEq)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Preview {
    Image,
    Pdf,
    Video,
    Audio,
    Archive,
    Text { text: String, truncated: bool },
    Other,
}

fn ext(path: &Path) -> String {
    path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default()
}

pub fn kind(path: &Path) -> Preview {
    match ext(path).as_str() {
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" | "svg" | "ico" | "avif" => Preview::Image,
        "pdf" => Preview::Pdf,
        "mp4" | "webm" | "mov" | "m4v" => Preview::Video,
        "mp3" | "wav" | "ogg" | "m4a" | "flac" | "aac" => Preview::Audio,
        _ if crate::archive::kind_of(path).is_some() => Preview::Archive,
        _ => match read_text(path) {
            Some((text, truncated)) => Preview::Text { text, truncated },
            None => Preview::Other,
        },
    }
}

/// First TEXT_LIMIT bytes as UTF-8 if they look like text (no NUL, valid UTF-8 up to a cut char).
pub fn read_text(path: &Path) -> Option<(String, bool)> {
    let mut f = std::fs::File::open(path).ok()?;
    let mut buf = Vec::new();
    f.by_ref().take(TEXT_LIMIT as u64 + 1).read_to_end(&mut buf).ok()?;
    let truncated = buf.len() > TEXT_LIMIT;
    buf.truncate(TEXT_LIMIT);
    if buf.contains(&0) {
        return None;
    }
    match String::from_utf8(buf) {
        Ok(s) => Some((s, truncated)),
        Err(e) => {
            let ok = e.utf8_error().valid_up_to();
            // A multi-byte char cut at the limit is fine; anything else is binary.
            if truncated && ok + 4 >= TEXT_LIMIT {
                let mut b = e.into_bytes();
                b.truncate(ok);
                String::from_utf8(b).ok().map(|s| (s, true))
            } else {
                None
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_and_binary() {
        let d = tempfile::tempdir().unwrap();
        let t = d.path().join("ghi-chu.md");
        std::fs::write(&t, "Xin chào NTCOM").unwrap();
        assert_eq!(kind(&t), Preview::Text { text: "Xin chào NTCOM".into(), truncated: false });
        let b = d.path().join("blob.bin");
        std::fs::write(&b, [0u8, 1, 2, 3]).unwrap();
        assert_eq!(kind(&b), Preview::Other);
        assert_eq!(kind(Path::new("x.PDF")), Preview::Pdf);
    }

    #[test]
    fn long_text_is_cut_on_a_char() {
        let d = tempfile::tempdir().unwrap();
        let t = d.path().join("long.txt");
        std::fs::write(&t, "ệ".repeat(TEXT_LIMIT)).unwrap();
        let (s, cut) = read_text(&t).unwrap();
        assert!(cut && s.len() <= TEXT_LIMIT && s.chars().all(|c| c == 'ệ'));
    }
}
