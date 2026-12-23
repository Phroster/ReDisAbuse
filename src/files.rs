//! Where the game finds its files: the original disc, and a folder for saved games and settings.

use std::fs;
use std::path::PathBuf;
use std::rc::Rc;

use crate::disc::Disc;

pub struct Files {
    pub disc: Disc,
    folder: PathBuf,
}

impl Files {
    pub fn new(disc: Disc, folder: PathBuf) -> Self {
        Files { disc, folder }
    }

    /// Reads a file from the disc, or one that the game has written itself.
    pub fn read(&self, path: &str) -> Option<Rc<[u8]>> {
        self.disc.read(path).or_else(|| self.read_local(path))
    }

    pub fn read_local(&self, path: &str) -> Option<Rc<[u8]>> {
        fs::read(self.local(path)?).ok().map(Rc::from)
    }

    pub fn write_local(&self, path: &str, data: &[u8]) -> bool {
        let Some(path) = self.local(path) else { return false };
        if let Some(folder) = path.parent() {
            let _ = fs::create_dir_all(folder);
        }
        // Write next to the old file first, so that a crash cannot leave half a saved game behind.
        let new = path.with_extension("new");
        fs::write(&new, data).and_then(|_| fs::rename(&new, &path)).is_ok()
    }

    /// A path inside the game's own folder. Scripts must not reach outside it.
    pub fn local(&self, path: &str) -> Option<PathBuf> {
        let path = path.replace('\\', "/");
        let safe = !path.is_empty() && path.split('/').all(|p| !p.is_empty() && p != ".." && !p.contains(':'));
        safe.then(|| self.folder.join(path))
    }
}
