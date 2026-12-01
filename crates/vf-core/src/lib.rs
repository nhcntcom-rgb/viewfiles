//! viewfiles core. Pure Rust, no UI, so it is tested on any OS in CI.
//! Clean-room: written from the public README of gelenmedya/rustyfiles only (see docs/CLEANROOM.md).

pub mod archive;
pub mod index;
pub mod listing;
pub mod preview;

/// Folders the name index never walks (caches, VCS, package trees).
pub const SKIP_DIRS: &[&str] = &[
    ".git", "node_modules", "$Recycle.Bin", "System Volume Information", ".Trash", ".cache",
    "AppData", "Library",
];
