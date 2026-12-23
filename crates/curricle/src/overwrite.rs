//! What an export finds in its folder: a file of the person is not replaced without being asked.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use curricle_core::model::{hash_of, sha256};
use serde_json::{Map, Value};

/// Where the package lists what was written, below its folder.
pub(crate) const MANIFEST: &str = "private/manifest.json";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum State {
    New,
    Equal,
    /// What Curricle wrote there last time, now with other content.
    Replaced,
    /// Something that Curricle did not write as it is now.
    Refused,
    /// A folder has its name, something that is not a folder is on the way, or the folder takes no files.
    Blocked,
    /// Reached through a symbolic link, which would take the writing somewhere else.
    Linked,
}

/// The files of a package, sorted by what writing them would do.
#[derive(Debug, Default)]
pub(crate) struct Targets {
    pub new: Vec<String>,
    pub replaced: Vec<String>,
    /// Refused without `--replace`, and replaced with it.
    pub forced: Vec<String>,
    pub equal: Vec<String>,
    pub refused: Vec<String>,
    pub linked: Vec<String>,
    pub blocked: Vec<String>,
}

/// What the manifest of an earlier export in a folder says, when nobody has changed it since.
#[derive(Debug, Default)]
pub(crate) struct Last {
    pub written: BTreeMap<String, String>,
    ours: bool,
    /// The checksums of the printed files: another version has others.
    pub files: Option<Value>,
}

/// Add the checksum that shows later that the manifest is as Curricle wrote it.
pub(crate) fn seal(manifest: &mut Map<String, Value>) {
    let checksum = hash_of(manifest);
    manifest.insert("checksum".into(), checksum.into());
}

fn unsealed(bytes: &[u8]) -> Option<Map<String, Value>> {
    let mut manifest: Map<String, Value> = serde_json::from_slice(bytes).ok()?;
    let checksum = manifest.shift_remove("checksum")?;
    (checksum.as_str() == Some(&hash_of(&manifest))).then_some(manifest)
}

/// Whether a part of the path below `base` is a symbolic link. `base` itself is what the person chose.
fn linked(base: &Path, relative: &Path) -> bool {
    let mut path = base.to_path_buf();
    relative.components().any(|part| {
        path.push(part);
        fs::symlink_metadata(&path).is_ok_and(|m| m.is_symlink())
    })
}

/// Read the manifest of the folder `below` the chosen one.
pub(crate) fn last(base: &Path, below: &Path) -> Last {
    let relative = below.join(MANIFEST);
    if linked(base, &relative) || !base.join(&relative).is_file() {
        return Last::default();
    }
    let manifest = fs::read(base.join(&relative)).ok().and_then(|b| unsealed(&b));
    let ours = manifest.is_some();
    let files = manifest.as_ref().and_then(|m| m.get("files").cloned());
    let written = manifest
        .and_then(|mut m| m.shift_remove("written"))
        .and_then(|w| serde_json::from_value(w).ok())
        .unwrap_or_default();
    Last { written, ours, files }
}

/// Whether a file can be made in a folder, or in the nearest one above it that exists.
fn writable(folder: &Path) -> bool {
    match folder.ancestors().find(|f| fs::symlink_metadata(f).is_ok() || f.as_os_str().is_empty()) {
        Some(there) if there.as_os_str().is_empty() => tempfile::tempfile_in(".").is_ok(),
        Some(there) => there.is_dir() && tempfile::NamedTempFile::new_in(there).is_ok(),
        None => false,
    }
}

fn state(base: &Path, relative: &Path, name: &str, bytes: &[u8], last: &Last) -> State {
    if linked(base, relative) {
        return State::Linked;
    }
    let path = base.join(relative);
    if path.is_dir() || !path.parent().is_none_or(writable) {
        return State::Blocked;
    }
    match fs::symlink_metadata(&path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => State::New,
        Ok(meta) if meta.is_file() => {
            let Ok(there) = fs::read(&path) else { return State::Refused };
            if there == bytes {
                State::Equal
            } else if (name == MANIFEST && last.ours) || last.written.get(name) == Some(&sha256(&there)) {
                State::Replaced
            } else {
                State::Refused
            }
        }
        _ => State::Refused,
    }
}

/// Look at every target before anything is written.
pub(crate) fn targets(base: &Path, below: &Path, package: &[(String, Vec<u8>)], last: &Last) -> Targets {
    let mut out = Targets::default();
    for (name, bytes) in package {
        let list = match state(base, &below.join(name), name, bytes, last) {
            State::New => &mut out.new,
            State::Equal => &mut out.equal,
            State::Replaced => &mut out.replaced,
            State::Refused => &mut out.refused,
            State::Linked => &mut out.linked,
            State::Blocked => &mut out.blocked,
        };
        list.push(name.clone());
    }
    out
}
