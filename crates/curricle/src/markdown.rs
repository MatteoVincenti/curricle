//! The passages of a text for the writing rules: in Markdown, the marks of structure are not words.

use curricle_text::lint::Role;

/// A passage of a file.
#[derive(Debug)]
pub(crate) struct Block {
    /// Line of the file where the passage begins, counted from 1.
    pub line: usize,
    pub role: Role,
    /// Line of the heading above, or 0: passages under one heading belong together.
    pub section: usize,
    pub text: String,
}

/// Plain text: every line that holds something is one bullet.
pub(crate) fn lines(text: &str) -> Vec<Block> {
    let block = |(i, line): (usize, &str)| Block {
        line: i + 1,
        role: Role::Bullet,
        section: 0,
        text: line.trim_start_matches(['-', '*', '•', ' ']).to_string(),
    };
    text.lines().enumerate().filter(|(_, l)| !l.trim().is_empty()).map(block).collect()
}

/// What a line of Markdown is.
enum Line<'a> {
    Blank,
    Heading(&'a str),
    Bullet(&'a str),
    /// A code fence: a block of its own, which the rules report as something pasted.
    Fence(&'a str),
    Words(&'a str),
}

/// Headings, bullets and paragraphs, without front matter, comments, rules and emphasis.
pub(crate) fn blocks(text: &str) -> Vec<Block> {
    let all: Vec<&str> = text.lines().collect();
    let mut out: Vec<Block> = Vec::new();
    let (mut section, mut open, mut marks) = (0, false, Marks::default());
    for (i, raw) in all.iter().enumerate().skip(front_matter(&all)) {
        marks.in_list = out.last().is_some_and(|b| b.role == Role::Bullet);
        let visible = marks.visible(raw, &all[i + 1..]);
        let block = |role, section, text: &str| Block { line: i + 1, role, section, text: text.to_string() };
        match kind(&visible) {
            Line::Blank => open = false,
            Line::Heading(words) => {
                section = i + 1;
                out.push(block(Role::Other, section, words));
                open = false;
            }
            Line::Bullet(words) => {
                out.push(block(Role::Bullet, section, words));
                open = true;
            }
            Line::Fence(mark) => {
                out.push(block(Role::Other, section, mark));
                open = false;
            }
            // A wrapped line goes on with the bullet or the paragraph above.
            Line::Words(words) => match out.last_mut().filter(|_| open) {
                Some(above) => {
                    above.text.push(' ');
                    above.text.push_str(words);
                }
                None => {
                    out.push(block(Role::Other, section, words));
                    open = true;
                }
            },
        }
    }
    out.iter_mut().for_each(finish);
    out
}

/// A paragraph of whole sentences is a summary; a date or a line of contacts is not.
fn finish(block: &mut Block) {
    block.text = unemphasize(&unlink(&block.text));
    if block.role == Role::Other && block.text.ends_with(['.', '!', '?']) && block.line != block.section {
        block.role = Role::Summary;
    }
}

/// How many lines the front matter takes: from a first `---` to the next one.
fn front_matter(lines: &[&str]) -> usize {
    // Between two rules can stand a list; between the marks of front matter stands a key.
    let key = |l: &&str| {
        l.split_once(':').is_some_and(|(k, _)| {
            !k.is_empty() && k.chars().all(|c| c.is_alphanumeric() || matches!(c, '_' | '-' | ' '))
        }) && !l.starts_with(['-', ' '])
    };
    if lines.first().is_none_or(|l| l.trim_end() != "---") || !lines.get(1).is_some_and(key) {
        return 0;
    }
    let end = lines.iter().skip(1).position(|l| matches!(l.trim_end(), "---" | "..."));
    end.map_or(0, |at| at + 2)
}

/// What is open at the end of a line. In code, `<!--` is not a comment and hides nothing.
#[derive(Default)]
struct Marks {
    comment: bool,
    /// The back ticks that close a span of code.
    span: Option<String>,
    /// The mark that closes a block of code.
    fence: Option<String>,
    /// Below a bullet, four spaces are the place of its text. Elsewhere they make a line of code.
    in_list: bool,
}

impl Marks {
    /// The part of a line outside `<!-- -->`. `later` are the lines after it.
    fn visible(&mut self, line: &str, later: &[&str]) -> String {
        if self.in_fence(line) {
            return line.to_string();
        }
        let mut out = String::new();
        let mut rest = line;
        loop {
            let end = if self.comment { Some("-->".to_string()) } else { self.span.clone() };
            if let Some(end) = end {
                let found = rest.split_once(end.as_str());
                if !self.comment {
                    out.push_str(found.map_or(rest, |(before, _)| before));
                    out.push_str(if found.is_some() { &end } else { "" });
                }
                let Some((_, after)) = found else { return out };
                rest = after;
                (self.comment, self.span) = (false, None);
                continue;
            }
            let Some(at) = rest.find(['`', '<']) else { return out + rest };
            let ticks = rest[at..].len() - rest[at..].trim_start_matches('`').len();
            let taken = if rest[at..].starts_with("<!--") {
                self.comment = true;
                out.push_str(&rest[..at]);
                rest = &rest[at + 4..];
                continue;
            } else {
                at + ticks.max(1)
            };
            let mark = "`".repeat(ticks);
            // Back ticks that nothing closes in the paragraph are only back ticks.
            let paragraph = later.iter().take_while(|l| !l.trim().is_empty());
            let closes = |l: &str| ticks > 0 && l.contains(&mark);
            if closes(&rest[taken..]) || paragraph.into_iter().any(|l| closes(l)) {
                self.span = Some(mark);
            }
            out.push_str(&rest[..taken]);
            rest = &rest[taken..];
        }
    }

    fn in_fence(&mut self, line: &str) -> bool {
        let text = line.trim();
        if let Some(mark) = &self.fence {
            if text.starts_with(mark.as_str()) && text.chars().all(|c| mark.starts_with(c)) {
                self.fence = None;
            }
            return true;
        }
        let first =
            text.chars().next().filter(|c| matches!(c, '`' | '~') && !self.comment && self.span.is_none());
        let mark: String = first.map_or(String::new(), |f| text.chars().take_while(|c| *c == f).collect());
        let code = !self.in_list && (line.starts_with("    ") || line.starts_with('\t'));
        if code || mark.len() < 3 || text[mark.len()..].contains('`') {
            return false;
        }
        self.fence = Some(mark);
        true
    }
}

fn kind(line: &str) -> Line<'_> {
    let mut text = line.trim();
    while let Some(quoted) = text.strip_prefix('>') {
        text = quoted.trim_start();
    }
    // Horizontal rules, underlines of headings and the line under the head of a table.
    if text.chars().all(|c| matches!(c, '-' | '*' | '_' | '=' | '|' | ':' | ' ')) {
        return Line::Blank;
    }
    if text.starts_with("```") || text.starts_with("~~~") {
        return Line::Fence(text);
    }
    let unmarked = text.trim_start_matches('#');
    if (1..=6).contains(&(text.len() - unmarked.len())) && unmarked.starts_with(' ') {
        return Line::Heading(unmarked.trim().trim_end_matches('#').trim_end());
    }
    match item(text) {
        Some(words) => Line::Bullet(words),
        None => Line::Words(text.trim_matches('|').trim()),
    }
}

/// The words of a list item, after `-`, `*`, `+`, `•` or a number.
fn item(text: &str) -> Option<&str> {
    let after = text.strip_prefix(['-', '*', '+', '•']).or_else(|| {
        let after = text.trim_start_matches(|c: char| c.is_ascii_digit());
        let digits = text.len() - after.len();
        (1..=2).contains(&digits).then(|| after.strip_prefix(['.', ')'])).flatten()
    })?;
    after.starts_with(char::is_whitespace).then(|| after.trim_start())
}

/// `[text](address)` becomes the text and the address, so that the address is still checked.
fn unlink(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some((before, after)) = rest.split_once("](") {
        let Some((name, label)) = before.rsplit_once('[') else { break };
        let Some((address, tail)) = after.split_once(')') else { break };
        out.push_str(name.trim_end_matches('!'));
        out.push_str(label);
        out.push(' ');
        out.push_str(address);
        rest = tail;
    }
    out + rest
}

/// Take away the `*` and `_` that come in pairs around words.
fn unemphasize(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut keep = vec![true; chars.len()];
    let mut openers: Vec<(usize, usize, char)> = Vec::new();
    let mut at = 0;
    while at < chars.len() {
        let mark = chars[at];
        let length = chars[at..].iter().take_while(|c| **c == mark).count();
        if matches!(mark, '*' | '_') {
            let before = at.checked_sub(1).map(|i| chars[i]);
            let after = chars.get(at + length).copied();
            let solid = |c: Option<char>| c.is_some_and(|c| !c.is_whitespace());
            let letter = |c: Option<char>| c.is_some_and(char::is_alphanumeric);
            let pair = openers.iter().rposition(|o| o.1 == length && o.2 == mark);
            match pair {
                Some(found) if solid(before) && !letter(after) => {
                    let start = openers[found].0;
                    keep[start..start + length].fill(false);
                    keep[at..at + length].fill(false);
                    openers.truncate(found);
                }
                _ if solid(after) && !letter(before) => openers.push((at, length, mark)),
                _ => {}
            }
        }
        at += length;
    }
    chars.into_iter().zip(keep).filter_map(|(c, keep)| keep.then_some(c)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seen(text: &str) -> Vec<(usize, Role, String)> {
        blocks(text).into_iter().map(|b| (b.line, b.role, b.text)).collect()
    }

    #[test]
    fn structure_is_not_text_and_lines_keep_their_numbers() {
        let text = "---\ntitle: x\n---\n# Jane Example ##\n\n<!--\nnote\n-->\n**Backend** developer of \
                    _booking_ systems.\n\n- Built the `user_id` API,\n  in Python.\n2. [Site](https://example.com)\n***\n";
        assert_eq!(
            seen(text),
            [
                (4, Role::Other, "Jane Example".into()),
                (9, Role::Summary, "Backend developer of booking systems.".into()),
                (11, Role::Bullet, "Built the `user_id` API, in Python.".into()),
                (13, Role::Bullet, "Site https://example.com".into()),
            ]
        );
    }

    #[test]
    fn a_comment_in_code_and_a_rule_at_the_top_hide_nothing() {
        let text = "Use `<!--` to start it. Synergy was leveraged.\n\nMore words.\n";
        let all: Vec<_> = seen(text).into_iter().map(|(_, _, t)| t).collect();
        assert_eq!(all, ["Use `<!--` to start it. Synergy was leveraged.", "More words."]);
        assert_eq!(seen("Open ` tick <!-- hidden --> end\n")[0].2, "Open ` tick  end");
        for hidden in [
            "Use `<!--\nto` open it.\n\nSynergy.\n",
            "```html\n<!--\n```\n\nSynergy.\n",
            "~~~\n<!--\n~~~\nSynergy.\n",
        ] {
            assert_eq!(seen(hidden).last().unwrap().2.trim(), "Synergy.", "{hidden}");
        }
        assert_eq!(seen("One <!-- two\n\n`three` --> four\n").last().unwrap().2.trim(), "four");
        let shown = seen("    ```\n\nSynergy. <!-- hidden -->\n");
        assert_eq!(shown.last().unwrap().2.trim(), "Synergy.");
        let ruled = "---\nSynergy was leveraged.\n---\nMore words.\n";
        assert_eq!(seen(ruled).len(), 2, "{:?}", seen(ruled));
        assert_eq!(seen("---\ntitle: x\ntags:\n  - a\n---\nWords.\n").len(), 1);
    }

    #[test]
    fn marks_that_come_alone_stay() {
        for text in ["2 * 3 = 6", "snake_case_name", "a_", "*", "rated 5* by users"] {
            assert_eq!(unemphasize(text), text);
        }
        assert_eq!(unemphasize("***both*** and __this__"), "both and this");
    }
}
