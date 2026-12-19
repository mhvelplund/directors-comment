//! Sidecar resolution for one source file.
//!
//! Search order: the per-file sidecar, the `.dc.yaml` in the file's own
//! directory, then each parent's `.dc.yaml`, nearest first, until a `root`
//! is reached (that file is still searched). With `git_root`, a directory
//! containing `.git` also ends the search. The search for an id stops at
//! the first hit.

use crate::sidecar::{self, Body, Entries, Sidecar};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;

pub struct Layer {
    pub source: PathBuf,
    pub entries: Entries,
}

pub struct Hit {
    pub comment: String,
    pub source: PathBuf,
}

pub struct Resolver {
    git_root: bool,
    cache: HashMap<PathBuf, Option<Result<Rc<Sidecar>, String>>>,
}

impl Resolver {
    // <dc ca85b1d1-d623-48eb-925a-021eb7bab1a9>
    pub fn new(git_root: bool) -> Self {
        Resolver { git_root, cache: HashMap::new() }
    }
    // </dc ca85b1d1-d623-48eb-925a-021eb7bab1a9>

    // <dc 2175da1e-3bcc-4cd9-abfd-0ef24c96185e>
    /// Loads a sidecar once. `None` means the file does not exist.
    pub fn load(&mut self, path: &Path) -> Option<Result<Rc<Sidecar>, String>> {
        self.cache.entry(path.to_path_buf()).or_insert_with(|| path.is_file().then(|| sidecar::load(path).map(Rc::new))).clone()
    }
    // </dc 2175da1e-3bcc-4cd9-abfd-0ef24c96185e>

    // <dc df737065-9fb5-44f9-9767-958df21432b5>
    /// The sidecar layers that describe `file`, nearest first, and any
    /// sidecars that could not be read.
    pub fn layers(&mut self, file: &Path) -> (Vec<Layer>, Vec<(PathBuf, String)>) {
        let (mut layers, mut errors) = (Vec::new(), Vec::new());
        let Some(dir) = file.parent() else { return (layers, errors) };
        let name = file.file_name().unwrap().to_string_lossy().to_string();

        let per_file = dir.join(sidecar::per_file_name(&name));
        match self.load(&per_file) {
            Some(Ok(sc)) => {
                if let Body::PerFile(e) = &sc.body {
                    layers.push(Layer { source: per_file, entries: e.clone() });
                }
            }
            Some(Err(e)) => errors.push((per_file, e)),
            None => {}
        }

        let mut d = Some(dir);
        while let Some(cur) = d {
            let path = cur.join(sidecar::DIR_SIDECAR);
            let mut stop = false;
            match self.load(&path) {
                Some(Ok(sc)) => {
                    stop = sc.root;
                    let rel = file.strip_prefix(cur).map(|r| r.to_string_lossy().replace('\\', "/")).unwrap_or_default();
                    if let Body::PerDir(files) = &sc.body
                        && let Some(e) = files.get(&rel)
                    {
                        layers.push(Layer { source: path, entries: e.clone() });
                    }
                }
                Some(Err(e)) => errors.push((path, e)),
                None => {}
            }
            if stop || (self.git_root && cur.join(".git").exists()) {
                break;
            }
            d = cur.parent();
        }
        (layers, errors)
    }
    // </dc df737065-9fb5-44f9-9767-958df21432b5>
}

// <dc 643ac668-39d7-40ed-9610-9d587838705b>
/// All layers that define an id, nearest first. The first one wins.
pub fn hits(layers: &[Layer], id: &str) -> Vec<Hit> {
    layers.iter().filter_map(|l| l.entries.get(id).map(|c| Hit { comment: c.clone(), source: l.source.clone() })).collect()
}
// </dc 643ac668-39d7-40ed-9610-9d587838705b>
