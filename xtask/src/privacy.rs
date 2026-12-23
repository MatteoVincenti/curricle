//! Nothing personal enters the repository: no private paths, no real contacts, no unknown documents.

use std::io::Read as _;
use std::path::Path;
use std::process::{Command, Output};

use regex::Regex;

use crate::{Result, files, output, root, text};

/// Folders of invented people. Every document outside them is refused.
const SYNTHETIC: [&str; 2] = ["fixtures/", "docs/examples/"];
const DOCUMENTS: [&str; 8] = ["pdf", "docx", "doc", "odt", "rtf", "pages", "xlsx", "zip"];
/// Domains that nobody can own, or that belong to projects this repository names.
const DOMAINS: [&str; 8] = [
    "example.com",
    "example.org",
    "example.net",
    "example",
    "test",
    "invalid",
    "users.noreply.github.com",
    "anthropic.com",
];

/// The files of the working folder, or what the next commit takes.
pub(crate) fn run(staged: bool) -> Result {
    let list = if staged {
        text("git", &["diff", "--cached", "--name-only", "--diff-filter=ACMR", "-z"])?
            .split('\0')
            .filter(|f| !f.is_empty())
            .map(Into::into)
            .collect()
    } else {
        files()?
    };
    let mut scanner = Scanner::new()?;
    for path in list {
        let name = path.to_string_lossy().replace('\\', "/");
        scanner.name(&name);
        if let Some(content) = content(&path, staged)? {
            scanner.text(&name, &content);
        }
    }
    scanner.finish()
}

/// What `git push` is about to send, as Git tells the `pre-push` hook: one reference per line.
pub(crate) fn pushed() -> Result {
    let mut lines = String::new();
    std::io::stdin().read_to_string(&mut lines).map_err(|e| e.to_string())?;
    scan_push(root(), &lines)
}

/// The commits of a range such as `main..branch`.
pub(crate) fn range(range: &str) -> Result {
    let mut scanner = Scanner::new()?;
    for commit in rev_list(root(), &[range])? {
        scanner.commit(root(), &commit)?;
    }
    scanner.finish()
}

/// Every commit that the push adds: the working folder can differ from all of them.
fn scan_push(repo: &Path, lines: &str) -> Result {
    let mut scanner = Scanner::new()?;
    for line in lines.lines() {
        let words: Vec<_> = line.split_whitespace().collect();
        let [_, local, _, remote] = words[..] else {
            return Err(format!("privacy: Git gave a line that is not understood: {line}"));
        };
        // A reference that is deleted sends nothing.
        if local.bytes().all(|b| b == b'0') {
            continue;
        }
        // An annotated tag has a message of its own.
        if git(repo, &["cat-file", "-t", local])?.stdout.starts_with(b"tag") {
            let tag = git(repo, &["cat-file", "tag", local])?.stdout;
            scanner.text(&format!("tag {}", short(local)), &String::from_utf8_lossy(&tag));
        }
        // A new branch, or a remote commit that is not here: whatever no remote has.
        let known = git(repo, &["cat-file", "-e", &format!("{remote}^{{commit}}")])?.status.success();
        let range = format!("{remote}..{local}");
        let commits =
            if known { rev_list(repo, &[&range])? } else { rev_list(repo, &[local, "--not", "--remotes"])? };
        for commit in commits {
            scanner.commit(repo, &commit)?;
        }
    }
    scanner.finish()
}

fn git(repo: &Path, args: &[&str]) -> Result<Output> {
    Command::new("git").args(args).current_dir(repo).output().map_err(|e| format!("git: {e}"))
}

fn succeeded(repo: &Path, args: &[&str]) -> Result<Vec<u8>> {
    let out = git(repo, args)?;
    if out.status.success() { Ok(out.stdout) } else { Err(String::from_utf8_lossy(&out.stderr).into_owned()) }
}

fn rev_list(repo: &Path, args: &[&str]) -> Result<Vec<String>> {
    let list = succeeded(repo, &[&["rev-list"], args].concat())?;
    Ok(String::from_utf8_lossy(&list).lines().map(str::to_string).collect())
}

fn short(commit: &str) -> &str {
    commit.get(..10).unwrap_or(commit)
}

struct Scanner {
    rules: Vec<(&'static str, Regex)>,
    email: Regex,
    problems: Vec<String>,
}

impl Scanner {
    fn new() -> Result<Self> {
        let rules = [
            ("path of a home folder", r"(?:/Users/|/home/|C:\\Users\\)[A-Za-z0-9._-]+"),
            ("reference to a private journal", r"\b(?:JRN|AGT|TST|DSG|SEC|OPS)-[0-9]{2,}\b"),
            (
                "private key or token",
                r"-----BEGIN [A-Z ]*PRIVATE KEY-----|\bgh[pousr]_[A-Za-z0-9]{30,}\b|\bsk-[A-Za-z0-9_-]{24,}\b|\bnpm_[A-Za-z0-9]{30,}\b",
            ),
        ];
        let rules = rules
            .iter()
            .map(|(n, r)| Regex::new(r).map(|r| (*n, r)))
            .collect::<std::result::Result<_, _>>()
            .map_err(|e| e.to_string())?;
        let email = Regex::new(r"[A-Za-z0-9._%+-]+@([A-Za-z0-9-]+(?:\.[A-Za-z0-9-]+)+)")
            .map_err(|e| e.to_string())?;
        Ok(Self { rules, email, problems: Vec::new() })
    }

    /// The path of a file of the repository.
    fn name(&mut self, name: &str) {
        let extension = name.rsplit_once('.').map(|(_, e)| e.to_lowercase()).unwrap_or_default();
        if DOCUMENTS.contains(&extension.as_str()) && !SYNTHETIC.iter().any(|s| name.starts_with(s)) {
            self.problems.push(format!("{name}: a document outside the synthetic fixtures"));
        }
        if name.split('/').any(|p| p == ".career") {
            self.problems.push(format!("{name}: part of a workspace"));
        }
    }

    /// The content of a file or of a message, which `label` names.
    fn text(&mut self, label: &str, content: &str) {
        for (i, line) in content.lines().enumerate() {
            for (what, rule) in &self.rules {
                if let Some(hit) = rule.find(line).filter(|h| !allowed(h.as_str())) {
                    self.problems.push(format!("{label}:{}: {what}: {}", i + 1, hit.as_str()));
                }
            }
            for hit in self.email.captures_iter(line) {
                let domain = hit[1].to_lowercase();
                let public = DOMAINS.iter().any(|d| domain == *d || domain.ends_with(&format!(".{d}")));
                if !public && !allowed(&hit[0]) {
                    self.problems.push(format!("{label}:{}: email address: {}", i + 1, &hit[0]));
                }
            }
        }
    }

    /// The message of a commit and the files that it adds or changes.
    fn commit(&mut self, repo: &Path, commit: &str) -> Result {
        let message = succeeded(repo, &["log", "-1", "--format=%B", commit])?;
        let label = format!("commit {}", short(commit));
        self.text(&format!("{label} message"), &String::from_utf8_lossy(&message));
        // `-c` lists, for a merge, what differs from every parent: the work done in the merge itself.
        let changed = succeeded(
            repo,
            &[
                "diff-tree",
                "--root",
                "-r",
                "-c",
                "--no-renames",
                "--no-commit-id",
                "--name-only",
                "-z",
                commit,
            ],
        )?;
        for name in String::from_utf8_lossy(&changed).split('\0').filter(|n| !n.is_empty()) {
            // A file that was deleted, or a submodule, has no content in this commit.
            let blob = git(repo, &["cat-file", "blob", &format!("{commit}:{name}")])?;
            if !blob.status.success() {
                continue;
            }
            self.name(name);
            if let Ok(content) = String::from_utf8(blob.stdout) {
                self.text(&format!("{label} {name}"), &content);
            }
        }
        Ok(())
    }

    fn finish(self) -> Result {
        let problems = self.problems.join("\n");
        if problems.is_empty() { Ok(()) } else { Err(format!("privacy failed\n{problems}")) }
    }
}

/// Invented home folders that tests and documents use, and the address that signs the commits of Dependabot.
fn allowed(hit: &str) -> bool {
    hit == concat!("support@", "github.com")
        || ["/Users/example", "/home/example", "/home/runner", "/Users/runner"]
            .iter()
            .any(|a| hit.starts_with(a))
}

/// The text of a file, from the index when the commit is about to take it. Binary files have none.
fn content(path: &Path, staged: bool) -> Result<Option<String>> {
    let bytes = if staged {
        output("git", &["show", &format!(":{}", path.to_string_lossy().replace('\\', "/"))])?.stdout
    } else {
        std::fs::read(root().join(path)).map_err(|e| e.to_string())?
    };
    Ok(String::from_utf8(bytes).ok())
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;

    /// A repository of its own in the temporary folder, removed at the end.
    struct Repo(PathBuf);

    impl Drop for Repo {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    impl Repo {
        fn new(name: &str) -> Self {
            let folder = std::env::temp_dir().join(format!("curricle-xtask-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&folder);
            assert!(std::fs::create_dir_all(&folder).is_ok());
            let repo = Self(folder);
            repo.git(&["init", "--quiet", "--initial-branch=main"]);
            repo
        }

        /// Without the settings and the hooks of the computer that runs the test.
        fn git(&self, args: &[&str]) -> String {
            let settings = [
                "user.name=Giulia Esempio",
                "user.email=giulia@example.com",
                "commit.gpgsign=false",
                "tag.gpgsign=false",
                "core.hooksPath=none",
            ];
            let mut command = Command::new("git");
            command.current_dir(&self.0).args(settings.iter().flat_map(|s| ["-c", *s])).args(args);
            for name in ["GIT_DIR", "GIT_WORK_TREE", "GIT_INDEX_FILE"] {
                command.env_remove(name);
            }
            let out = command.output().map_err(|e| e.to_string());
            assert!(out.as_ref().is_ok_and(|o| o.status.success()), "git {args:?}: {out:?}");
            out.map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default()
        }

        fn commit(&self, file: &str, content: &str, message: &str) -> String {
            assert!(std::fs::write(self.0.join(file), content).is_ok());
            self.git(&["add", "-A"]);
            self.git(&["commit", "--quiet", "--allow-empty", "-m", message]);
            self.git(&["rev-parse", "HEAD"])
        }

        fn push(&self, local: &str, remote: &str) -> String {
            let line = format!("refs/heads/main {local} refs/heads/main {remote}\n");
            scan_push(&self.0, &line).err().unwrap_or_default()
        }
    }

    const NONE: &str = "0000000000000000000000000000000000000000";
    // Put together here, so that this file does not hold what it looks for.
    const PATH: &str = concat!("/Users/", "giulia-invented");

    #[test]
    fn what_was_committed_and_then_removed_is_still_found() {
        let repo = Repo::new("removed");
        let base = repo.commit("a.txt", "clean", "test: start");
        repo.commit("a.txt", PATH, "test: add");
        let tip = repo.commit("a.txt", "clean again", &format!("test: remove {PATH}"));
        for remote in [base.as_str(), NONE] {
            let said = repo.push(&tip, remote);
            assert!(said.contains("a.txt:1: path of a home folder"), "{said}");
            assert!(said.contains("message:1: path of a home folder"), "{said}");
        }
        // What the remote has already is not looked at again, and a deletion sends nothing.
        assert_eq!(repo.push(&tip, &tip), "");
        assert_eq!(repo.push(NONE, &tip), "");
    }

    #[test]
    fn a_new_branch_is_read_from_the_commits_that_no_remote_has() {
        let repo = Repo::new("branch");
        let old = repo.commit("a.txt", PATH, "test: published");
        repo.git(&["update-ref", "refs/remotes/origin/main", &old]);
        let tip = repo.commit("a.txt", "clean", "test: new work");
        assert_eq!(repo.push(&tip, NONE), "");
        repo.git(&["tag", "-a", "v1", "-m", PATH]);
        let tag = repo.git(&["rev-parse", "v1"]);
        assert!(repo.push(&tag, NONE).contains("tag "));
    }

    #[test]
    fn the_work_done_inside_a_merge_is_found() {
        let repo = Repo::new("merge");
        let base = repo.commit("a.txt", "one", "test: start");
        repo.git(&["checkout", "--quiet", "-b", "side"]);
        repo.commit("b.txt", "two", "test: side");
        repo.git(&["checkout", "--quiet", "main"]);
        repo.commit("c.txt", "three", "test: main");
        repo.git(&["merge", "--quiet", "--no-commit", "side"]);
        let tip = repo.commit("d.txt", PATH, "test: merge");
        assert!(repo.push(&tip, &base).contains("d.txt:1"));
    }
}
