//! A small file chooser that lists folders and supported images.

use std::fs;
use std::path::{Path, PathBuf};

pub const IMAGE_EXTENSIONS: &[&str] = &["gif", "png", "jpg", "jpeg", "webp", "bmp"];

#[derive(Clone)]
pub struct Entry {
    pub name: String,
    pub path: PathBuf,
    pub is_dir: bool,
}

pub struct Browser {
    pub dir: PathBuf,
    pub entries: Vec<Entry>,
    pub selected: usize,
    pub scroll: usize,
    pub error: Option<String>,
    exts: &'static [&'static str],
}

fn has_extension(path: &Path, exts: &[&str]) -> bool {
    path.extension().and_then(|e| e.to_str()).is_some_and(|e| exts.contains(&e.to_ascii_lowercase().as_str()))
}

impl Browser {
    pub fn new(start: &Path, exts: &'static [&'static str]) -> Self {
        let mut b = Browser { dir: start.to_owned(), entries: vec![], selected: 0, scroll: 0, error: None, exts };
        b.load(start.to_owned());
        b
    }

    pub fn load(&mut self, dir: PathBuf) {
        let mut dirs = vec![];
        let mut files = vec![];
        match fs::read_dir(&dir) {
            Ok(rd) => {
                for e in rd.flatten() {
                    let name = e.file_name().to_string_lossy().into_owned();
                    if name.starts_with('.') {
                        continue;
                    }
                    let path = e.path();
                    let is_dir = path.is_dir();
                    if is_dir {
                        dirs.push(Entry { name, path, is_dir });
                    } else if has_extension(&path, self.exts) {
                        files.push(Entry { name, path, is_dir });
                    }
                }
                self.error = None;
            }
            Err(e) => {
                self.error = Some(format!("no puedo leer {}: {e}", dir.display()));
                return;
            }
        }
        let key = |e: &Entry| e.name.to_lowercase();
        dirs.sort_by_key(key);
        files.sort_by_key(key);
        let mut entries = vec![];
        if let Some(parent) = dir.parent() {
            entries.push(Entry { name: "..".into(), path: parent.to_owned(), is_dir: true });
        }
        entries.extend(dirs);
        entries.extend(files);
        self.entries = entries;
        self.dir = dir;
        self.selected = 0;
        self.scroll = 0;
    }

    /// Open a folder, or return the chosen file.
    pub fn activate(&mut self, index: usize) -> Option<PathBuf> {
        let entry = self.entries.get(index)?.clone();
        if entry.is_dir {
            self.load(entry.path);
            None
        } else {
            Some(entry.path)
        }
    }

    pub fn up(&mut self) {
        if let Some(parent) = self.dir.parent() {
            let parent = parent.to_owned();
            self.load(parent);
        }
    }

    pub fn move_selection(&mut self, delta: isize, visible: usize) {
        if self.entries.is_empty() {
            return;
        }
        let max = self.entries.len() as isize - 1;
        self.selected = (self.selected as isize + delta).clamp(0, max) as usize;
        self.keep_visible(visible);
    }

    pub fn scroll_by(&mut self, delta: isize, visible: usize) {
        let max = self.entries.len().saturating_sub(visible) as isize;
        self.scroll = (self.scroll as isize + delta).clamp(0, max.max(0)) as usize;
    }

    pub fn keep_visible(&mut self, visible: usize) {
        if self.selected < self.scroll {
            self.scroll = self.selected;
        } else if visible > 0 && self.selected >= self.scroll + visible {
            self.scroll = self.selected + 1 - visible;
        }
    }
}
