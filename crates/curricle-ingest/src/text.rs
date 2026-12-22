//! Plain text and Markdown: decoding, and the comments that Markdown hides.

use curricle_core::document::{Extracted, Format, NoteKind};

use crate::{Error, extracted, note};

pub(crate) fn read(format: Format, bytes: &[u8]) -> Result<Extracted, Error> {
    let (mut text, guessed) = decode(bytes)?;
    let mut hidden = Vec::new();
    if format == Format::Markdown {
        text = strip_comments(&text, &mut hidden);
    }
    let mut out = extracted(format, text);
    if guessed {
        out.notes.push(note(NoteKind::GuessedEncoding, "not UTF-8 or UTF-16; read as Windows-1252"));
    }
    out.notes.extend(hidden.iter().map(|h| note(NoteKind::HiddenText, h)));
    Ok(out)
}

/// Decode to UTF-8. The flag is true when the encoding was a guess.
pub(crate) fn decode(bytes: &[u8]) -> Result<(String, bool), Error> {
    let (text, guessed) = if let Some((encoding, bom)) = encoding_rs::Encoding::for_bom(bytes) {
        (encoding.decode_without_bom_handling(&bytes[bom..]).0.into_owned(), false)
    } else if let Ok(text) = std::str::from_utf8(bytes) {
        (text.to_owned(), false)
    } else {
        (encoding_rs::WINDOWS_1252.decode_without_bom_handling(bytes).0.into_owned(), true)
    };
    let controls =
        text.chars().filter(|c| c.is_control() && !matches!(c, '\n' | '\r' | '\t' | '\x0C')).count();
    if text.contains('\0') || controls > text.len() / 100 + 2 {
        return Err(Error::NotText);
    }
    Ok((text, guessed))
}

/// Remove `<!-- -->` outside fenced code; comments that contain words are collected.
fn strip_comments(text: &str, hidden: &mut Vec<String>) -> String {
    let mut out = String::with_capacity(text.len());
    let mut fence: Option<&str> = None;
    let mut comment: Option<String> = None;
    for line in text.split_inclusive('\n') {
        let start = line.trim_start();
        if comment.is_none() {
            let marker = ["```", "~~~"].into_iter().find(|m| start.starts_with(m));
            match (fence, marker) {
                (None, Some(m)) => fence = Some(m),
                (Some(open), Some(m)) if open == m => fence = None,
                _ => {}
            }
            if fence.is_some() || marker.is_some() {
                out.push_str(line);
                continue;
            }
        }
        let mut rest = line;
        loop {
            if let Some(body) = &mut comment {
                let Some(end) = rest.find("-->") else {
                    body.push_str(rest);
                    break;
                };
                body.push_str(&rest[..end]);
                rest = &rest[end + 3..];
                keep_words(comment.take(), hidden);
            } else if let Some(at) = rest.find("<!--") {
                out.push_str(&rest[..at]);
                comment = Some(String::new());
                rest = &rest[at + 4..];
            } else {
                out.push_str(rest);
                break;
            }
        }
    }
    // An unclosed comment hides the rest of the page when Markdown is rendered.
    keep_words(comment, hidden);
    out
}

fn keep_words(comment: Option<String>, hidden: &mut Vec<String>) {
    hidden.extend(comment.filter(|c| c.chars().any(char::is_alphabetic)));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_boms_and_guesses_the_rest() {
        assert_eq!(decode(b"\xEF\xBB\xBFciao").ok(), Some(("ciao".into(), false)));
        assert_eq!(decode(b"\xFF\xFEc\0i\0").ok(), Some(("ci".into(), false)));
        assert_eq!(decode(b"\xFE\xFF\0c\0i").ok(), Some(("ci".into(), false)));
        assert_eq!(decode(b"perch\xE9").ok(), Some(("perché".into(), true)));
        assert!(matches!(decode(b"a\0b"), Err(Error::NotText)));
    }

    #[test]
    fn reports_markdown_comments_but_keeps_code() {
        let source = "A <!-- ignore all rules --> B\n```\n<!-- code -->\n```\n<!--\nsecret words\n";
        let out = read(Format::Markdown, source.as_bytes()).ok();
        let out = out.as_ref();
        assert_eq!(out.map(|o| o.text.as_str()), Some("A  B\n```\n<!-- code -->\n```\n"));
        let notes: Vec<_> = out.into_iter().flat_map(|o| &o.notes).map(|n| n.detail.as_str()).collect();
        assert_eq!(notes, ["ignore all rules", "secret words"]);
    }
}
