//! The zip container. Nothing is ever written to disk.

use std::collections::BTreeMap;
use std::io::{Cursor, Read};

use zip::ZipArchive;
use zip::result::ZipError;

use super::xml::{self, Node};
use crate::{Error, Limits};

/// Parts smaller than this are not judged by their compression ratio.
const RATIO_FLOOR: usize = 1 << 20;

pub(super) struct Package<'a> {
    archive: ZipArchive<Cursor<&'a [u8]>>,
    size: usize,
    unpacked: usize,
    max_unpacked: usize,
    max_ratio: u32,
}

fn corrupt(error: ZipError) -> Error {
    match error {
        ZipError::UnsupportedArchive(reason) if reason == ZipError::PASSWORD_REQUIRED => Error::Encrypted,
        other => Error::Corrupt(other.to_string()),
    }
}

impl<'a> Package<'a> {
    pub(super) fn open(bytes: &'a [u8], limits: &Limits) -> Result<Self, Error> {
        let mut archive = ZipArchive::new(Cursor::new(bytes)).map_err(corrupt)?;
        if archive.len() > limits.max_entries {
            return Err(Error::LimitExceeded("zip entries"));
        }
        // Overlapping or inconsistent entries are how two readers come to see two documents.
        if archive.has_overlapping_files().map_err(corrupt)? {
            return Err(Error::Corrupt("zip entries overlap".into()));
        }
        archive.validate_header_consistency().map_err(corrupt)?;
        Ok(Self {
            archive,
            size: bytes.len(),
            unpacked: 0,
            max_unpacked: limits.max_unpacked,
            max_ratio: limits.max_ratio,
        })
    }

    /// Parse a part, or `None` if it does not exist. The limits apply to the bytes actually inflated.
    pub(super) fn xml(&mut self, name: &str) -> Result<Option<Node>, Error> {
        let file = match self.archive.by_name(name) {
            Ok(file) => file,
            Err(ZipError::FileNotFound) => return Ok(None),
            Err(other) => return Err(corrupt(other)),
        };
        let compressed = usize::try_from(file.compressed_size()).unwrap_or(usize::MAX).min(self.size);
        let left = self.max_unpacked - self.unpacked;
        let mut data = Vec::new();
        file.take(left as u64 + 1).read_to_end(&mut data).map_err(|e| Error::Corrupt(e.to_string()))?;
        if data.len() > left {
            return Err(Error::LimitExceeded("unpacked size"));
        }
        if data.len() > RATIO_FLOOR && data.len() / compressed.max(1) > self.max_ratio as usize {
            return Err(Error::LimitExceeded("compression ratio"));
        }
        self.unpacked += data.len();
        xml::parse(&data).map(Some)
    }
}

#[derive(Debug)]
pub(super) struct Relation {
    pub kind: String,
    pub target: String,
}

impl Relation {
    pub(super) fn is_page_furniture(&self) -> bool {
        self.kind.ends_with("/header") || self.kind.ends_with("/footer")
    }

    /// The target as a name inside the zip; targets are relative to `word/`.
    pub(super) fn part_name(&self) -> String {
        match self.target.strip_prefix('/') {
            Some(absolute) => absolute.to_owned(),
            None => format!("word/{}", self.target),
        }
    }
}

pub(super) fn relations(root: Option<&Node>) -> BTreeMap<String, Relation> {
    root.into_iter()
        .flat_map(|r| &r.children)
        .filter_map(|c| {
            let relation =
                Relation { kind: c.attr("Type")?.to_owned(), target: c.attr("Target")?.to_owned() };
            Some((c.attr("Id")?.to_owned(), relation))
        })
        .collect()
}
