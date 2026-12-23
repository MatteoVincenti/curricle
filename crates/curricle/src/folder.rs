//! A folder of documents given to `ingest`: which files are read, and why the others are not.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Component, Path};

use curricle_core::contacts;
use serde::Serialize;

use crate::import::is_address;
use curricle_text::normalize::composed;

use crate::out::{Exit, Failure, Result};
use crate::overwrite;

/// Most documents that one command reads from folders.
const MAX_FILES: usize = 200;
/// A home folder given by mistake is not walked to its end.
const MAX_ENTRIES: usize = 20_000;
/// Never entered: the workspace itself, and folders of programs that hold no documents of a person.
const NEVER: [&str; 3] = [".career", "node_modules", ".git"];
const FORMATS: [&str; 14] = [
    "pdf", "docx", "md", "markdown", "txt", "text", "html", "htm", "xhtml", "json", "yaml", "yml", "toml",
    "csv",
];

/// Which part of a folder to read.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Choice<'a> {
    pub recursive: bool,
    /// Files and folders to leave out: a name, or a path from the folder that is read.
    pub exclude: &'a [String],
}

#[derive(Debug)]
pub(crate) struct Listed {
    pub target: String,
    pub in_folder: bool,
}

#[derive(Debug, Serialize)]
pub(crate) struct Skipped {
    name: String,
    reason: String,
}

impl Skipped {
    /// Names are printed for the agent: contacts in them are hidden, and they stay on one line.
    pub(crate) fn new(name: &str, reason: &str) -> Self {
        let clean = |t: &str| contacts::mask(&t.replace(char::is_control, " "));
        Self { name: clean(name), reason: clean(reason) }
    }

    pub(crate) fn line(&self) -> String {
        format!("skipped {}: {}", self.name, self.reason)
    }
}

#[derive(Default)]
struct Walk {
    /// The folder that the person named, to compare paths with `--exclude`.
    top: String,
    /// Which values of `--exclude` left something out.
    used: BTreeSet<String>,
    files: Vec<Listed>,
    skipped: Vec<Skipped>,
    entries: usize,
}

/// Put the documents of each folder in the place of the folder.
pub(crate) fn expand(targets: &[String], choice: Choice<'_>) -> Result<(Vec<Listed>, Vec<Skipped>)> {
    let exclude: Vec<String> = choice.exclude.iter().map(|x| slashed(Path::new(x))).collect();
    if let Some(odd) = exclude.iter().find(|x| x.is_empty() || x.contains(['*', '?'])) {
        let message = format!("--exclude {odd:?}: give a name or a path, without wildcards");
        return Err(Failure::new(Exit::Usage, "bad_exclude", message));
    }
    let choice = Choice { exclude: &exclude, ..choice };
    let mut walk = Walk::default();
    let mut found = 0;
    for target in targets {
        let path = Path::new(target);
        if target == "-" || is_address(target) || !path.is_dir() {
            walk.files.push(Listed { target: target.clone(), in_folder: false });
            continue;
        }
        refuse_inside(target, path)?;
        // An entry that is there counts, also when nobody would have read it.
        walk.used.extend(exclude.iter().filter(|x| there(path, x)).cloned());
        let before = walk.files.len();
        walk.top = slashed(path);
        walk.folder(path, choice)?;
        found += walk.files.len() - before;
    }
    if found > MAX_FILES {
        return Err(too_much(format!(
            "the folders hold {found} documents and at most {MAX_FILES} are read at once: name the files, \
             or leave some out with --exclude"
        )));
    }
    // A mistyped name would hand over the very document that the person wanted to keep out.
    if let Some(unused) = exclude.iter().find(|x| !walk.used.contains(*x)) {
        return Err(Failure::new(
            Exit::Input,
            "exclude_unmatched",
            format!("nothing in the folders is called {unused:?}, so nothing was imported: check --exclude"),
        ));
    }
    Ok((walk.files, walk.skipped))
}

/// Whether a folder holds this path, letter by letter. macOS and Windows would also find `secret` as `Secret`,
/// and the walk would then not leave it out.
fn there(folder: &Path, path: &str) -> bool {
    let mut at = folder.to_path_buf();
    path.split('/').all(|part| {
        // What stands behind a link is reached by its own path.
        if at != folder && at.is_symlink() {
            return false;
        }
        let entries = fs::read_dir(&at).into_iter().flatten().flatten();
        let mut names = entries.map(|e| e.file_name()).filter(|n| composed(&n.to_string_lossy()) == part);
        let Some(name) = names.next() else { return false };
        at.push(name);
        true
    })
}

/// With slashes, and with accents written in one way: a disk and a keyboard spell "à" differently.
fn slashed(path: &Path) -> String {
    composed(plain(&path.to_string_lossy().replace('\\', "/")))
}

/// A path without what the completion of a shell adds: `./private/` is `private`.
fn plain(path: &str) -> &str {
    let path = path.trim();
    let path = path.strip_prefix("./").unwrap_or(path);
    path.trim_end_matches(['/', '\\'])
}

fn too_much(message: String) -> Failure {
    Failure::new(Exit::Input, "limit_exceeded", message)
}

fn unreadable(path: &str, why: impl std::fmt::Display) -> Failure {
    Failure::new(Exit::Input, "file_unreadable", format!("{path}: {why}"))
}

/// Naming a folder that is never entered, or one inside it, does not open it either.
fn refuse_inside(target: &str, path: &Path) -> Result {
    let real = fs::canonicalize(path).map_err(|e| unreadable(target, e))?;
    let never = |c: Component<'_>| NEVER.iter().any(|n| c.as_os_str() == *n);
    if real.components().any(never) {
        return Err(unreadable(target, format!("nothing is read from {}", NEVER.join(", "))));
    }
    Ok(())
}

impl Walk {
    /// The files of one folder, sorted by name, and of its subfolders when asked.
    fn folder(&mut self, folder: &Path, choice: Choice<'_>) -> Result {
        let shown = folder.display().to_string();
        // A resume that Curricle wrote would come back as a document of the person, and prove itself. Other
        // files in the same folder are the person's.
        let mut ours = BTreeSet::new();
        if folder.join(overwrite::MANIFEST).is_file() {
            ours = overwrite::last(folder, Path::new("")).written.into_keys().collect();
            if ours.is_empty() {
                self.skip(folder, "a package that Curricle wrote");
                return Ok(());
            }
            ours.insert("private".into());
        }
        let mut entries: Vec<_> = fs::read_dir(folder)
            .and_then(|list| list.take(MAX_ENTRIES + 1).collect::<std::io::Result<_>>())
            .map_err(|e| unreadable(&shown, e))?;
        self.entries += entries.len();
        if self.entries > MAX_ENTRIES {
            return Err(too_much(format!("{shown}: more than {MAX_ENTRIES} files and folders")));
        }
        entries.sort_by_key(fs::DirEntry::file_name);
        for entry in entries {
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().into_owned();
            // The type of the entry itself: a link is not followed to find out what it points to.
            let kind = entry.file_type().map_err(|e| unreadable(&shown, e))?;
            if self.excluded(&path, &name, choice.exclude) {
                self.skip(&path, "excluded");
                continue;
            }
            if ours.contains(&name) {
                self.skip(&path, "part of a package that Curricle wrote");
                continue;
            }
            match left_out(&name, kind, choice) {
                Some(reason) => self.skip(&path, reason),
                None if kind.is_dir() => self.folder(&path, choice)?,
                None => match path.to_str() {
                    Some(target) => self.files.push(Listed { target: target.into(), in_folder: true }),
                    None => self.skip(&path, "its name is not readable text"),
                },
            }
        }
        Ok(())
    }

    /// Whether the person left this entry out, by its name or by its path.
    fn excluded(&mut self, path: &Path, name: &str, exclude: &[String]) -> bool {
        let (whole, name) = (slashed(path), composed(name));
        let inner = whole.strip_prefix(self.top.as_str()).map(|p| p.trim_start_matches('/'));
        let same = |x: &str| {
            Path::new(x).is_absolute()
                && fs::canonicalize(x).ok().is_some_and(|x| fs::canonicalize(path).ok() == Some(x))
        };
        let found =
            exclude.iter().find(|x| **x == name || **x == whole || Some(x.as_str()) == inner || same(x));
        found.is_some_and(|x| {
            self.used.insert(x.clone());
            true
        })
    }

    fn skip(&mut self, path: &Path, reason: &str) {
        self.skipped.push(Skipped::new(&path.display().to_string(), reason));
    }
}

/// Why an entry of a folder is not read.
fn left_out(name: &str, kind: fs::FileType, choice: Choice<'_>) -> Option<&'static str> {
    if NEVER.contains(&name) {
        Some("never read")
    } else if kind.is_symlink() {
        Some("symbolic link")
    } else if name.starts_with('.') {
        Some("hidden")
    } else if kind.is_dir() {
        (!choice.recursive).then_some("a folder: --recursive reads it")
    } else if !kind.is_file() {
        Some("not a file")
    } else {
        let extension = name.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase()).unwrap_or_default();
        (!FORMATS.contains(&extension.as_str())).then_some("not a supported format")
    }
}
