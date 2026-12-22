//! Archives, npm packages, checksums and the bill of materials of a release. Nothing here publishes.

use std::fmt::Write as _;
use std::path::Path;

use serde_json::{Value, json};

use crate::generate::version;
use crate::{Result, read, root, text, write};

/// Rust target, name in npm, extension of the program.
const TARGETS: [(&str, &str, &str); 5] = [
    ("aarch64-apple-darwin", "darwin-arm64", ""),
    ("x86_64-apple-darwin", "darwin-x64", ""),
    ("x86_64-unknown-linux-musl", "linux-x64", ""),
    ("aarch64-unknown-linux-musl", "linux-arm64", ""),
    ("x86_64-pc-windows-msvc", "win32-x64", ".exe"),
];
const DOCUMENTS: [&str; 4] = ["README.md", "LICENSE-MIT", "LICENSE-APACHE", "CHANGELOG.md"];

/// The archive and the npm package of one target, from `target/TARGET/release`.
pub(crate) fn package(target: &str) -> Result {
    let (_, platform, extension) =
        TARGETS.iter().find(|(t, ..)| *t == target).ok_or_else(|| format!("unknown target {target}"))?;
    let version = version()?;
    let program = root().join(format!("target/{target}/release/curricle{extension}"));
    crate::generate::licenses()?;

    let folder = format!("curricle-{version}-{target}");
    let inside = root().join("dist").join(&folder);
    let _ = std::fs::remove_dir_all(&inside);
    copy(&program, &inside.join(format!("curricle{extension}")))?;
    for document in DOCUMENTS {
        copy(&root().join(document), &inside.join(document))?;
    }
    copy(&root().join("dist/THIRD-PARTY-LICENSES.txt"), &inside.join("THIRD-PARTY-LICENSES.txt"))?;
    for (shell, file) in [("bash", "curricle.bash"), ("zsh", "_curricle"), ("fish", "curricle.fish")] {
        write(
            format!("dist/{folder}/completions/{file}"),
            &text(&program.to_string_lossy(), &["completions", shell])?,
        )?;
    }
    // Windows opens zip files without other programs. Its own tar writes them; the one of Git does not.
    let tar = if cfg!(windows) { r"C:\Windows\System32\tar.exe" } else { "tar" };
    let archive = if extension.is_empty() { format!("{folder}.tar.gz") } else { format!("{folder}.zip") };
    let how = if extension.is_empty() { "-czf" } else { "-acf" };
    text(tar, &[how, &format!("dist/{archive}"), "-C", "dist", &folder])?;

    let npm = format!("dist/npm/curricle-{platform}");
    let (os, cpu) = platform.split_once('-').unwrap_or_default();
    write(
        format!("{npm}/package.json"),
        &pretty(&json!({
            "name": format!("curricle-{platform}"),
            "version": version,
            "description": format!("The Curricle program for {platform}. Install `curricle` instead."),
            "license": "MIT OR Apache-2.0",
            "repository": repository(),
            "os": [os],
            "cpu": [cpu],
            "files": ["bin", "LICENSE-MIT", "LICENSE-APACHE", "THIRD-PARTY-LICENSES.txt"],
        }))?,
    )?;
    write(
        format!("{npm}/README.md"),
        "The program of [Curricle](https://www.npmjs.com/package/curricle) for one platform.\n",
    )?;
    copy(&program, &root().join(format!("{npm}/bin/curricle{extension}")))?;
    for document in ["LICENSE-MIT", "LICENSE-APACHE"] {
        copy(&root().join(document), &root().join(&npm).join(document))?;
    }
    copy(&root().join("dist/THIRD-PARTY-LICENSES.txt"), &root().join(&npm).join("THIRD-PARTY-LICENSES.txt"))?;
    println!("wrote dist/{archive} and {npm}");
    Ok(())
}

/// The npm package that people install. It finds the program of their platform and runs it.
pub(crate) fn npm() -> Result {
    let version = version()?;
    let optional: serde_json::Map<String, Value> =
        TARGETS.iter().map(|(_, p, _)| (format!("curricle-{p}"), json!(version))).collect();
    write(
        "dist/npm/curricle/package.json",
        &pretty(&json!({
            "name": "curricle",
            "version": version,
            "description": "Local engine that guides your AI agent to a resume whose every sentence has a source",
            "keywords": ["resume", "cv", "career", "ats", "claude-code", "codex"],
            "license": "MIT OR Apache-2.0",
            "homepage": "https://github.com/MatteoVincenti/curricle",
            "repository": repository(),
            "bin": { "curricle": "bin/curricle.js" },
            "files": ["bin", "LICENSE-MIT", "LICENSE-APACHE"],
            "engines": { "node": ">=20" },
            "optionalDependencies": optional,
        }))?,
    )?;
    write("dist/npm/curricle/bin/curricle.js", &read("npm/curricle.js")?)?;
    for document in ["README.md", "LICENSE-MIT", "LICENSE-APACHE"] {
        copy(&root().join(document), &root().join("dist/npm/curricle").join(document))?;
    }
    println!("wrote dist/npm/curricle");
    Ok(())
}

/// A bill of materials in the CycloneDX format, from the lock file: name, version, licence and hash.
pub(crate) fn sbom() -> Result {
    let version = version()?;
    let metadata: Value =
        serde_json::from_str(&text(env!("CARGO"), &["metadata", "--locked", "--format-version", "1"])?)
            .map_err(|e| e.to_string())?;
    let lock = read("Cargo.lock")?;
    let checksum = |name: &str, version: &str| {
        let entry = lock.split("[[package]]").find(|e| {
            e.contains(&format!("name = \"{name}\"\n")) && e.contains(&format!("version = \"{version}\"\n"))
        })?;
        Some(entry.split_once("checksum = \"")?.1.split('"').next()?.to_string())
    };
    let linked = text(
        env!("CARGO"),
        &[
            "tree", "--locked", "-p", "curricle", "-e", "normal", "--target", "all", "--prefix", "none",
            "--format", "{p}",
        ],
    )?;
    let linked: std::collections::BTreeSet<(&str, &str)> = linked
        .lines()
        .filter_map(|l| {
            let mut words = l.split_whitespace();
            Some((words.next()?, words.next()?.trim_start_matches('v')))
        })
        .collect();
    let component = |package: &Value| {
        let (name, version) = (package["name"].as_str()?, package["version"].as_str()?);
        if !linked.contains(&(name, version)) || name == "curricle" {
            return None;
        }
        let mut c = json!({
            "type": "library",
            "name": name,
            "version": version,
            "purl": format!("pkg:cargo/{name}@{version}"),
            "bom-ref": format!("{name}@{version}"),
        });
        if let Some(licence) = package["license"].as_str() {
            // Old packages separate alternatives with a slash.
            c["licenses"] = json!([{ "expression": licence.replace(" / ", " OR ").replace('/', " OR ") }]);
        }
        if let Some(sum) = checksum(name, version) {
            c["hashes"] = json!([{ "alg": "SHA-256", "content": sum }]);
        }
        Some(c)
    };
    let components: Vec<Value> =
        metadata["packages"].as_array().into_iter().flatten().filter_map(component).collect();
    let bom = json!({
        "bomFormat": "CycloneDX",
        "specVersion": "1.6",
        "version": 1,
        "metadata": { "component": {
            "type": "application", "name": "curricle", "version": version,
            "purl": format!("pkg:cargo/curricle@{version}"), "bom-ref": format!("curricle@{version}"),
            "licenses": [{ "expression": "MIT OR Apache-2.0" }],
        } },
        "components": components,
    });
    write(format!("dist/curricle-{version}.cdx.json"), &pretty(&bom)?)?;
    println!("wrote dist/curricle-{version}.cdx.json: {} libraries", components.len());
    Ok(())
}

/// `SHA256SUMS` for the files that people download.
pub(crate) fn checksums() -> Result {
    let mut files: Vec<String> = std::fs::read_dir(root().join("dist"))
        .map_err(|e| e.to_string())?
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n.ends_with(".tar.gz") || n.ends_with(".zip") || n.ends_with(".cdx.json"))
        .collect();
    files.sort();
    let mut out = String::new();
    for file in &files {
        let bytes = std::fs::read(root().join("dist").join(file)).map_err(|e| e.to_string())?;
        let _ = writeln!(out, "{}  {file}", hex(&bytes));
    }
    write("dist/SHA256SUMS", &out)?;
    print!("{out}");
    Ok(())
}

fn hex(bytes: &[u8]) -> String {
    use sha2::Digest as _;
    sha2::Sha256::digest(bytes).iter().fold(String::new(), |mut s, b| {
        let _ = write!(s, "{b:02x}");
        s
    })
}

fn repository() -> Value {
    json!({ "type": "git", "url": "git+https://github.com/MatteoVincenti/curricle.git" })
}

fn pretty(value: &Value) -> Result<String> {
    serde_json::to_string_pretty(value).map(|s| s + "\n").map_err(|e| e.to_string())
}

fn copy(from: &Path, to: &Path) -> Result {
    let fail = |e: std::io::Error| format!("{} to {}: {e}", from.display(), to.display());
    std::fs::create_dir_all(to.parent().unwrap_or(root())).map_err(fail)?;
    // `copy` keeps the permission to execute.
    std::fs::copy(from, to).map(|_| ()).map_err(fail)
}
