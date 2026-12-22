//! WordprocessingML to light Markdown.

use std::collections::{BTreeMap, HashMap};

use curricle_core::document::{Note, NoteKind};

use super::package::Relation;
use super::xml::Node;
use crate::{Error, note, push_unique};

/// What a paragraph or character style says about its text.
#[derive(Debug, Clone, Copy, Default)]
struct Look {
    heading: Option<usize>,
    list: bool,
    vanish: Option<bool>,
    white: Option<bool>,
    tiny: Option<bool>,
}

impl Look {
    /// `self` wins over `base`.
    fn over(self, base: Look) -> Look {
        Look {
            heading: self.heading.or(base.heading),
            list: self.list || base.list,
            vanish: self.vanish.or(base.vanish),
            white: self.white.or(base.white),
            tiny: self.tiny.or(base.tiny),
        }
    }
}

/// An on/off property: present without a value means on.
fn switch(properties: &Node, name: &str) -> Option<bool> {
    let node = properties.child(name)?;
    Some(!matches!(node.attr("val"), Some("0" | "false" | "off" | "none")))
}

fn channels(hex: &str) -> Option<[u8; 3]> {
    let value = u32::from_str_radix(hex, 16).ok().filter(|_| hex.len() == 6)?;
    let [_, r, g, b] = value.to_be_bytes();
    Some([r, g, b])
}

fn run_look(properties: &Node) -> Look {
    Look {
        vanish: switch(properties, "vanish").or_else(|| switch(properties, "webHidden").filter(|on| *on)),
        white: properties
            .child("color")
            .and_then(|c| c.attr("val"))
            .map(|v| channels(v).is_some_and(|c| c.iter().all(|x| *x >= 0xEE))),
        // Sizes are in half points.
        tiny: properties.child("sz").and_then(|s| s.attr("val")?.parse::<u32>().ok()).map(|half| half < 4),
        ..Look::default()
    }
}

/// True when the element paints a background that white text would show on.
fn dark_background(properties: Option<&Node>) -> bool {
    let Some(properties) = properties else { return false };
    let shaded = properties.child("shd").is_some_and(|s| {
        s.attr("themeFill").is_some()
            || s.attr("fill").and_then(channels).is_some_and(|c| c.iter().any(|x| *x < 0xB0))
    });
    shaded || properties.child("highlight").is_some_and(|h| !matches!(h.attr("val"), Some("none" | "white")))
}

#[derive(Debug, Default)]
pub(super) struct Styles(HashMap<String, Look>);

impl Styles {
    pub(super) fn new(root: Option<&Node>) -> Self {
        let mut own = HashMap::new();
        for style in root.into_iter().flat_map(|r| &r.children).filter(|c| c.name == "style") {
            let Some(id) = style.attr("styleId") else { continue };
            let name = style.child("name").and_then(|n| n.attr("val")).unwrap_or(id).to_ascii_lowercase();
            let paragraph = style.child("pPr");
            let outline = paragraph
                .and_then(|p| p.child("outlineLvl"))
                .and_then(|o| o.attr("val")?.parse::<usize>().ok())
                .filter(|level| *level < 6)
                .map(|level| level + 1);
            let mut look = style.child("rPr").map(run_look).unwrap_or_default();
            look.heading = heading_level(&name).or(outline);
            look.list = name.starts_with("list") && name != "list paragraph"
                || paragraph.is_some_and(|p| p.child("numPr").is_some());
            let base = style.child("basedOn").and_then(|b| b.attr("val")).map(str::to_owned);
            own.insert(id.to_owned(), (look, base));
        }
        let resolved = own
            .iter()
            .map(|(id, (look, base))| {
                let mut look = *look;
                let mut next = base.as_ref();
                // A bounded walk: style chains may be circular.
                for _ in 0..10 {
                    let Some((parent, further)) = next.and_then(|b| own.get(b)) else { break };
                    look = look.over(*parent);
                    next = further.as_ref();
                }
                (id.clone(), look)
            })
            .collect();
        Self(resolved)
    }

    fn get(&self, properties: Option<&Node>, reference: &str) -> Look {
        properties
            .and_then(|p| p.child(reference))
            .and_then(|s| s.attr("val"))
            .map(|id| {
                self.0
                    .get(id)
                    .copied()
                    .unwrap_or(Look { heading: heading_level(&id.to_ascii_lowercase()), ..Look::default() })
            })
            .unwrap_or_default()
    }
}

fn heading_level(name: &str) -> Option<usize> {
    if name == "title" {
        return Some(1);
    }
    let level: usize = name.strip_prefix("heading")?.trim().parse().ok()?;
    (1..=9).contains(&level).then_some(level.min(6))
}

/// The text of one paragraph while its runs are read.
#[derive(Default)]
struct Paragraph<'x> {
    look: Look,
    on_dark: bool,
    text: String,
    hidden: String,
    boxes: Vec<&'x Node>,
}

pub(super) struct Walker<'s> {
    styles: &'s Styles,
    relations: &'s BTreeMap<String, Relation>,
    pub notes: Vec<Note>,
    pub links: Vec<String>,
    room: usize,
    /// Inside a shaded table cell.
    on_dark: bool,
}

impl<'s> Walker<'s> {
    pub(super) fn new(
        styles: &'s Styles,
        relations: &'s BTreeMap<String, Relation>,
        max_text: usize,
    ) -> Self {
        Self { styles, relations, notes: Vec::new(), links: Vec::new(), room: max_text, on_dark: false }
    }

    /// The blocks of a whole part, one per line.
    pub(super) fn part(&mut self, root: &Node) -> Result<String, Error> {
        let mut out = String::new();
        self.blocks(root, &mut out)?;
        Ok(out)
    }

    fn add_note(&mut self, kind: NoteKind, detail: &str) {
        let note = note(kind, detail);
        // Deduplication happens later; this keeps a hostile file from growing the list first.
        if self.notes.len() < 500 && self.notes.last() != Some(&note) {
            self.notes.push(note);
        }
    }

    fn blocks(&mut self, node: &Node, out: &mut String) -> Result<(), Error> {
        match node.name.as_str() {
            "p" => self.paragraph(node, out)?,
            "tbl" => self.table(node, out)?,
            "del" | "moveFrom" => self.add_note(NoteKind::LeftOut, "tracked deletions"),
            "AlternateContent" => {
                if let Some(branch) = node.child("Choice").or_else(|| node.child("Fallback")) {
                    self.blocks(branch, out)?;
                }
            }
            "sectPr" | "pPr" => {}
            _ => {
                for child in &node.children {
                    self.blocks(child, out)?;
                }
            }
        }
        Ok(())
    }

    fn table(&mut self, table: &Node, out: &mut String) -> Result<(), Error> {
        self.add_note(NoteKind::ComplexLayout, "tables are read row by row");
        let mut rows = Vec::new();
        collect(table, "tr", &mut rows);
        for row in rows {
            let mut cells = Vec::new();
            collect(row, "tc", &mut cells);
            let mut texts = Vec::new();
            for cell in cells {
                let before = self.on_dark;
                self.on_dark |= dark_background(cell.child("tcPr"));
                let mut text = String::new();
                for child in &cell.children {
                    self.blocks(child, &mut text)?;
                }
                self.on_dark = before;
                let joined =
                    text.split('\n').map(str::trim).filter(|l| !l.is_empty()).collect::<Vec<_>>().join(" ");
                if !joined.is_empty() {
                    texts.push(joined);
                }
            }
            if !texts.is_empty() {
                out.push_str(&texts.join(" | "));
                out.push('\n');
            }
        }
        Ok(())
    }

    fn paragraph(&mut self, node: &Node, out: &mut String) -> Result<(), Error> {
        let properties = node.child("pPr");
        let mut look = self.styles.get(properties, "pStyle");
        let numbered = properties.and_then(|p| p.child("numPr"));
        if let Some(numbered) = numbered {
            // Numbering 0 removes the list a style would give.
            look.list = numbered.child("numId").and_then(|n| n.attr("val")) != Some("0");
        }
        let mut paragraph =
            Paragraph { look, on_dark: self.on_dark || dark_background(properties), ..Paragraph::default() };
        for child in &node.children {
            self.inline(child, &mut paragraph);
        }
        if !paragraph.hidden.trim().is_empty() {
            self.add_note(NoteKind::HiddenText, &paragraph.hidden);
        }
        let text = paragraph.text.trim();
        if !text.is_empty() {
            let prefix = match (look.heading, look.list) {
                (Some(level), _) => format!("{} ", "#".repeat(level)),
                (None, true) => "- ".to_owned(),
                _ => String::new(),
            };
            self.room = self.room.checked_sub(text.len()).ok_or(Error::LimitExceeded("text"))?;
            if look.heading.is_some() {
                out.push('\n');
            }
            out.push_str(&prefix);
            out.push_str(text);
        }
        out.push('\n');
        for text_box in paragraph.boxes {
            self.add_note(NoteKind::ComplexLayout, "text boxes follow the paragraph that anchors them");
            self.blocks(text_box, out)?;
        }
        Ok(())
    }

    fn inline<'x>(&mut self, node: &'x Node, paragraph: &mut Paragraph<'x>) {
        match node.name.as_str() {
            "r" => return self.run(node, paragraph),
            "pPr" | "rPr" => return,
            "del" | "moveFrom" => return self.add_note(NoteKind::LeftOut, "tracked deletions"),
            "AlternateContent" => {
                if let Some(branch) = node.child("Choice").or_else(|| node.child("Fallback")) {
                    self.inline(branch, paragraph);
                }
                return;
            }
            "hyperlink" => {
                if let Some(relation) = node.attr("id").and_then(|id| self.relations.get(id)) {
                    push_unique(&mut self.links, relation.target.clone());
                }
            }
            "fldSimple" => self.field(node.attr("instr").unwrap_or_default()),
            // Equations and drawing text carry their characters directly.
            "t" => paragraph.text.push_str(&node.text()),
            _ => {}
        }
        for child in &node.children {
            self.inline(child, paragraph);
        }
    }

    fn field(&mut self, instruction: &str) {
        if let Some(rest) = instruction.trim().strip_prefix("HYPERLINK")
            && let Some(target) = rest.split('"').nth(1)
        {
            push_unique(&mut self.links, target.to_owned());
        }
    }

    fn run<'x>(&mut self, run: &'x Node, paragraph: &mut Paragraph<'x>) {
        let properties = run.child("rPr");
        let look = properties
            .map(run_look)
            .unwrap_or_default()
            .over(self.styles.get(properties, "rStyle"))
            .over(paragraph.look);
        let light = look.white == Some(true) && !paragraph.on_dark && !dark_background(properties);
        let hidden = look.vanish == Some(true) || look.tiny == Some(true) || light;
        let mut text = String::new();
        for child in &run.children {
            self.run_content(child, &mut text, &mut paragraph.boxes);
        }
        if hidden {
            paragraph.hidden.push_str(&text);
        } else {
            paragraph.text.push_str(&text);
        }
    }

    fn run_content<'x>(&mut self, node: &'x Node, text: &mut String, boxes: &mut Vec<&'x Node>) {
        match node.name.as_str() {
            "t" => text.push_str(&node.text()),
            "tab" | "ptab" => text.push('\t'),
            "br" | "cr" => text.push('\n'),
            "noBreakHyphen" => text.push('-'),
            "sym" => text.extend(symbol(node)),
            "instrText" => self.field(&node.text()),
            "delText" => self.add_note(NoteKind::LeftOut, "tracked deletions"),
            "commentReference" => self.add_note(NoteKind::LeftOut, "comments"),
            "txbxContent" => boxes.push(node),
            "AlternateContent" => {
                if let Some(branch) = node.child("Choice").or_else(|| node.child("Fallback")) {
                    self.run_content(branch, text, boxes);
                }
            }
            // Only containers that can hold a text box; their other text is not prose.
            _ => {
                for child in node.children.iter().filter(|c| !matches!(c.name.as_str(), "" | "t")) {
                    self.run_content(child, text, boxes);
                }
            }
        }
    }
}

/// A symbol font character. Codes of one byte are moved to the private area where such fonts keep
/// their glyphs, so that they are not mistaken for letters.
fn symbol(node: &Node) -> Option<char> {
    let code = u32::from_str_radix(node.attr("char")?, 16).ok()?;
    let font = node.attr("font").unwrap_or_default().to_ascii_lowercase();
    let pictorial = font.starts_with("wingdings") || font.starts_with("webdings") || font == "symbol";
    char::from_u32(if pictorial && code < 0x100 { code + 0xF000 } else { code })
}

/// Descendants of a kind, not looking inside them.
fn collect<'x>(node: &'x Node, name: &str, out: &mut Vec<&'x Node>) {
    for child in &node.children {
        if child.name == name {
            out.push(child);
        } else if child.name != "tbl" && child.name != "del" {
            collect(child, name, out);
        }
    }
}
