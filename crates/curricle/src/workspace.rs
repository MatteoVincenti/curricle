//! The `.career` folder. `career.json` is the only commit point: every other file is either immutable and
//! named after its content, or can be written again from it.

use std::collections::BTreeSet;
use std::fs::{self, File, OpenOptions};
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use curricle_core::dates::YearMonth;
use curricle_core::ledger::{self, Texts};
use curricle_core::model::{Career, SCHEMA, hash_of, sha256};
use curricle_core::view;
use curricle_text::Lang;
use jiff::{Timestamp, tz::TimeZone};
use serde::{Deserialize, Serialize};

use crate::out::{Exit, Failure, Result};

pub(crate) const FOLDER: &str = ".career";
const PATIENCE: Duration = Duration::from_secs(10);
const PROFILE_MARK: &str = "<!-- Written by curricle. Edits here are not read. sha256:";

#[derive(Serialize)]
struct Stored<'a> {
    checksum: &'a str,
    career: &'a Career,
}

#[derive(Deserialize)]
struct Loaded {
    checksum: String,
    career: serde_json::Value,
}

#[derive(Debug)]
pub(crate) struct Workspace {
    /// The `.career` folder.
    pub root: PathBuf,
    pub career: Career,
    pub texts: Texts,
    pub now: String,
    pub today: YearMonth,
    /// Held until the end of the command.
    _lock: Option<File>,
}

/// The current time, or `SOURCE_DATE_EPOCH` when a reproducible run asks for it.
pub(crate) fn clock() -> (String, YearMonth) {
    let fixed = std::env::var("SOURCE_DATE_EPOCH")
        .ok()
        .and_then(|s| s.parse().ok())
        .and_then(|s| Timestamp::from_second(s).ok());
    let zone = if fixed.is_some() { TimeZone::UTC } else { TimeZone::system() };
    let now = fixed.unwrap_or_else(Timestamp::now);
    let now = Timestamp::from_second(now.as_second()).unwrap_or(now);
    let date = zone.to_datetime(now).date();
    (now.to_string(), YearMonth { year: date.year(), month: Some(date.month()) })
}

fn broken(code: &str, message: impl std::fmt::Display) -> Failure {
    Failure::new(Exit::Workspace, code, message)
}

/// How to go on from a workspace that does not load.
fn recovery(root: &Path) -> String {
    format!(
        "Run `curricle restore FOLDER` with a backup in {}: this workspace is moved aside, not deleted. \
         Without a backup, `curricle delete` removes it",
        root.parent().unwrap_or(root).display()
    )
}

/// Find the workspace and hold its lock, without reading it: one that does not load can still be deleted.
pub(crate) fn hold(chosen: Option<&Path>) -> Result<(PathBuf, Option<File>)> {
    let root = match locate(chosen) {
        // Without its state the folder still holds the documents of the person.
        Err(f) if f.code == "state_damaged" => folder_of(chosen)?,
        found => found?,
    };
    if fs::symlink_metadata(&root)?.is_symlink() {
        return Err(broken("workspace_link", "the workspace is a symbolic link: use the real folder"));
    }
    let lock = lock(&root)?;
    Ok((root, lock))
}

/// Find the workspace: the folder that the person named, or the closest one above the current folder.
fn locate(chosen: Option<&Path>) -> Result<PathBuf> {
    if let Some(chosen) = chosen {
        let root = if chosen.ends_with(FOLDER) { chosen.to_path_buf() } else { chosen.join(FOLDER) };
        return if root.join("career.json").is_file() { Ok(root) } else { Err(missing(&root)) };
    }
    let here = std::env::current_dir()?;
    let found = here.ancestors().map(|d| d.join(FOLDER)).find(|d| d.join("career.json").is_file());
    found.ok_or_else(|| missing(&here.join(FOLDER)))
}

/// The folder where a workspace is, or would be.
fn folder_of(chosen: Option<&Path>) -> Result<PathBuf> {
    Ok(match chosen {
        Some(chosen) if chosen.ends_with(FOLDER) => chosen.to_path_buf(),
        Some(chosen) => chosen.join(FOLDER),
        None => std::env::current_dir()?.join(FOLDER),
    })
}

/// Whether a folder without `career.json` still holds something of a workspace.
fn leftovers(root: &Path) -> bool {
    ["originals", "texts", "PROFILE.md"].iter().any(|name| root.join(name).exists())
}

fn missing(root: &Path) -> Failure {
    if leftovers(root) {
        return broken(
            "state_damaged",
            format!("{} has lost its career.json. {}", root.display(), recovery(root)),
        );
    }
    broken(
        "no_workspace",
        format!(
            "there is no workspace at {}: run `curricle init` in the folder where you want it",
            root.display()
        ),
    )
}

impl Workspace {
    pub(crate) fn create(folder: &Path, language: Lang) -> Result<Self> {
        let root = folder.join(FOLDER);
        if root.join("career.json").exists() {
            return Err(broken("workspace_exists", format!("{} is already a workspace", folder.display())));
        }
        if leftovers(&root) {
            return Err(missing(&root));
        }
        private_folder(&root)?;
        // Personal data must not enter a repository by accident.
        write(&root.join(".gitignore"), b"*\n")?;
        let (now, today) = clock();
        let lock = lock(&root)?;
        let mut new =
            Self { root, career: Career::new(language), texts: Texts::default(), now, today, _lock: lock };
        new.save("init", vec![])?;
        Ok(new)
    }

    pub(crate) fn open(chosen: Option<&Path>) -> Result<Self> {
        let (root, lock) = hold(chosen)?;
        let career = load(&root)?;
        let mut texts = Texts::default();
        let posts = career.applications.iter().filter_map(|a| a.post.as_ref()).map(|p| &p.text);
        for hash in career.sources.iter().map(|s| &s.text).chain(posts) {
            let path = root.join("texts").join(format!("{hash}.md"));
            let text = fs::read_to_string(&path).map_err(|e| {
                broken("text_missing", format!("{}: {e}. {}", path.display(), recovery(&root)))
            })?;
            if sha256(text.as_bytes()) != *hash {
                return Err(broken(
                    "text_changed",
                    format!("{} was edited. {}", path.display(), recovery(&root)),
                ));
            }
            texts.0.insert(hash.clone(), text);
        }
        let issues = ledger::integrity(&career, &texts);
        if !issues.is_empty() {
            return Err(Failure::issues(
                Exit::Workspace,
                "state_modified_externally",
                format!("the stored knowledge does not hold together. {}", recovery(&root)),
                issues,
            ));
        }
        let (now, today) = clock();
        Ok(Self { root, career, texts, now, today, _lock: lock })
    }

    /// Store the state. The new texts go first, so that the commit never points at a missing file.
    pub(crate) fn save(&mut self, what: &str, items: Vec<String>) -> Result {
        if !what.is_empty() {
            self.career.log(&self.now, what, items);
        }
        self.career.rev += 1;
        for (hash, text) in &self.texts.0 {
            let path = self.root.join("texts").join(format!("{hash}.md"));
            if !path.exists() {
                write(&path, text.as_bytes())?;
            }
        }
        let checksum = hash_of(&self.career);
        let mut json = serde_json::to_vec_pretty(&Stored { checksum: &checksum, career: &self.career })?;
        json.push(b'\n');
        write(&self.root.join("career.json"), &json)?;
        self.write_profile()
    }

    /// Keep the bytes of a document under their hash.
    pub(crate) fn keep_original(&self, bytes: &[u8]) -> Result<String> {
        let hash = sha256(bytes);
        let path = self.root.join("originals").join(&hash);
        if !path.exists() {
            write(&path, bytes)?;
        }
        Ok(hash)
    }

    /// Delete the files that the state no longer mentions.
    pub(crate) fn sweep(&self) -> Result<Vec<PathBuf>> {
        let mut used: BTreeSet<String> = BTreeSet::new();
        for s in &self.career.sources {
            used.extend([s.original.clone(), format!("{}.md", s.text)]);
        }
        for p in self.career.applications.iter().filter_map(|a| a.post.as_ref()) {
            used.extend([p.original.clone(), format!("{}.md", p.text)]);
        }
        let mut gone = Vec::new();
        for folder in ["originals", "texts"] {
            for entry in fs::read_dir(self.root.join(folder)).into_iter().flatten().flatten() {
                if !used.contains(&*entry.file_name().to_string_lossy()) {
                    fs::remove_file(entry.path())?;
                    gone.push(entry.path());
                }
            }
        }
        Ok(gone)
    }

    /// The knowledge as a page that a person can open. A page that they edited is left alone.
    fn write_profile(&self) -> Result {
        let path = self.root.join("PROFILE.md");
        if self.profile_edited() {
            return Ok(());
        }
        let name = self.career.identity.name.as_deref().unwrap_or("PROFILE");
        let body = format!("# {name}\n\n{}", view::knowledge(&self.career, true));
        let page = format!("{PROFILE_MARK}{} -->\n{body}", sha256(body.as_bytes()));
        write(&path, page.as_bytes())
    }

    pub(crate) fn profile_edited(&self) -> bool {
        let Ok(page) = fs::read(self.root.join("PROFILE.md")) else { return false };
        // A page saved in another encoding was edited too.
        let Ok(page) = String::from_utf8(page) else { return true };
        let Some((mark, body)) = page.split_once('\n') else { return true };
        mark.strip_prefix(PROFILE_MARK).and_then(|h| h.strip_suffix(" -->")) != Some(&sha256(body.as_bytes()))
    }

    pub(crate) fn task_folder(&self, id: &str) -> PathBuf {
        self.root.join("state").join("tasks").join(id)
    }

    /// Packets hold parts of the sources: they live only as long as their task.
    pub(crate) fn drop_packets(&self, keep: Option<&str>) {
        for entry in fs::read_dir(self.root.join("state").join("tasks")).into_iter().flatten().flatten() {
            if keep.is_none_or(|k| entry.file_name() != k) {
                let _ = fs::remove_dir_all(entry.path());
            }
        }
    }

    /// Folder of the files printed for the current version.
    pub(crate) fn output_folder(&self, slug: &str, variant: &str) -> PathBuf {
        self.root.join("applications").join(slug).join(variant)
    }
}

/// The stored knowledge of a workspace, when its file is as Curricle wrote it.
pub(crate) fn load(root: &Path) -> Result<Career> {
    let path = root.join("career.json");
    let damaged = |e: &dyn std::fmt::Display| {
        broken("state_damaged", format!("{}: {e}. {}", path.display(), recovery(root)))
    };
    let text = fs::read_to_string(&path).map_err(|e| match e.kind() {
        // Deleted while this command waited for the lock.
        std::io::ErrorKind::NotFound => missing(root),
        std::io::ErrorKind::InvalidData => damaged(&e),
        _ => e.into(),
    })?;
    let stored: Loaded = serde_json::from_str(&text).map_err(|e| damaged(&e))?;
    // There is one version of the format. A migration will be a step from one name to the next, here.
    let schema = stored.career.get("schema").and_then(|s| s.as_str()).unwrap_or_default().to_string();
    if schema != SCHEMA {
        return Err(broken(
            "schema_unsupported",
            format!("this workspace uses {schema:?} and this engine reads {SCHEMA:?}: update curricle"),
        ));
    }
    let career: Career = serde_json::from_value(stored.career).map_err(|e| damaged(&e))?;
    if hash_of(&career) != stored.checksum {
        return Err(broken(
            "state_modified_externally",
            format!(
                "career.json was changed outside curricle; corrections go through `curricle next`. {}",
                recovery(root)
            ),
        ));
    }
    Ok(career)
}

/// One command at a time. A folder that cannot be written has no concurrent writers either.
pub(crate) fn lock(root: &Path) -> Result<Option<File>> {
    let mut options = OpenOptions::new();
    options.create(true).truncate(false).write(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt as _;
        options.mode(0o600);
    }
    let Ok(file) = options.open(root.join("lock")) else {
        return Ok(None);
    };
    let started = Instant::now();
    while file.try_lock().is_err() {
        if started.elapsed() > PATIENCE {
            return Err(broken(
                "workspace_busy",
                "another curricle command is running in this workspace: wait for it to end, or stop that \
                 process",
            ));
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    Ok(Some(file))
}

pub(crate) fn private_folder(path: &Path) -> Result {
    let mut folders = fs::DirBuilder::new();
    folders.recursive(true);
    // Also the folders on the way, not only the last one.
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt as _;
        folders.mode(0o700);
    }
    folders.create(path)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        fs::set_permissions(path, fs::Permissions::from_mode(0o700))?;
    }
    Ok(())
}

/// Write a whole file or nothing. Temporary files are created with permissions for the owner only.
pub(crate) fn write(path: &Path, bytes: &[u8]) -> Result {
    let folder = path.parent().unwrap_or(Path::new("."));
    if !folder.is_dir() {
        private_folder(folder)?;
    }
    let mut file = tempfile::NamedTempFile::new_in(folder)?;
    file.write_all(bytes)?;
    file.as_file().sync_all()?;
    file.persist(path).map_err(|e| Failure::from(e.error))?;
    Ok(())
}

/// A path as the agent can use it from the current folder.
pub(crate) fn shown(path: &Path) -> String {
    let here = std::env::current_dir().unwrap_or_default();
    let shown = path.strip_prefix(&here).unwrap_or(path).display().to_string().replace('\\', "/");
    if shown.is_empty() { ".".into() } else { shown }
}
