//! Collects the glyphs of one page and decides which of them a reader can see.

use hayro_interpret::font::{Glyph, GlyphRun};
use hayro_interpret::hayro_cmap::BfString;
use hayro_interpret::{
    BlendMode, ClipPath, Device, DrawMode, DrawProps, Image, ImageDrawProps, Paint, SoftMask,
};
use hayro_syntax::object::{Dict, String as PdfString};
use kurbo::{Affine, BezPath, Point, Rect, Shape};

use super::{decode_string, stop};
use crate::Limits;

/// Smaller text is not readable on screen or paper.
const TINY: f64 = 2.0;
/// Painted areas remembered per page to judge light text.
const MAX_AREAS: usize = 4000;
/// Paths and images per document; far above real documents, low enough to stop drawing bombs.
const MAX_OPERATIONS: usize = 1_000_000;

/// What is left to spend, shared by all pages.
pub(super) struct Budget {
    text: usize,
    operations: usize,
}

impl Budget {
    pub(super) fn new(limits: &Limits) -> Self {
        // Every glyph costs at least one byte, so this also bounds the number of glyphs.
        Self { text: limits.max_text, operations: MAX_OPERATIONS }
    }

    fn operation(&mut self) {
        match self.operations.checked_sub(1) {
            Some(left) => self.operations = left,
            None => stop("drawing operations"),
        }
    }

    fn glyph(&mut self, bytes: usize) {
        match self.text.checked_sub(bytes.max(1)) {
            Some(left) => self.text = left,
            None => stop("text"),
        }
    }
}

/// A piece of text placed on the page, in points from the top left.
#[derive(Debug, Clone)]
pub(super) struct Item {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub size: f32,
    pub text: String,
    pub font: Option<String>,
}

#[derive(Debug, Default)]
pub(super) struct Found {
    pub visible: Vec<Item>,
    pub hidden: Vec<Item>,
    pub images: u32,
    pub unmapped: usize,
}

/// A marked content sequence whose `ActualText` replaces the glyphs inside it.
struct Replacement {
    text: String,
    depth: usize,
    /// The first glyph, extended over the following ones.
    item: Option<(Item, bool)>,
    glyphs: String,
    count: usize,
}

pub(super) struct Collector<'b> {
    page: Rect,
    budget: &'b mut Budget,
    found: Found,
    dark: Vec<Rect>,
    opacity: Vec<f32>,
    depth: usize,
    replacement: Option<Replacement>,
}

impl<'b> Collector<'b> {
    pub(super) fn new(width: f64, height: f64, budget: &'b mut Budget) -> Self {
        Self {
            page: Rect::new(0.0, 0.0, width, height),
            budget,
            found: Found::default(),
            dark: Vec::new(),
            opacity: Vec::new(),
            depth: 0,
            replacement: None,
        }
    }

    pub(super) fn finish(mut self) -> Found {
        self.close_replacement();
        self.found
    }

    fn keep(&mut self, item: Item, visible: bool) {
        if visible {
            self.found.visible.push(item);
        } else {
            self.found.hidden.push(item);
        }
    }

    /// The text of the replacement is used only if its length fits the glyphs: otherwise it could
    /// say anything while the page shows something else.
    fn close_replacement(&mut self) {
        let Some(replacement) = self.replacement.take() else { return };
        let Some((mut item, visible)) = replacement.item else { return };
        if replacement.text.chars().count() <= replacement.count * 3 + 2 {
            item.text = replacement.text;
        } else {
            let mut unseen = item.clone();
            unseen.text = replacement.text;
            self.keep(unseen, false);
            item.text = replacement.glyphs;
        }
        self.keep(item, visible);
    }

    fn glyph(&mut self, item: Item, visible: bool) {
        let Some(replacement) = &mut self.replacement else {
            self.keep(item, visible);
            return;
        };
        replacement.count += 1;
        replacement.glyphs.push_str(&item.text);
        match &mut replacement.item {
            Some((first, seen)) => {
                first.width = first.width.max(item.x + item.width - first.x);
                first.size = first.size.max(item.size);
                *seen |= visible;
            }
            None => replacement.item = Some((item, visible)),
        }
    }

    fn visible(&self, origin: Point, size: f64, props: &DrawProps<'_>, mode: &DrawMode) -> bool {
        if matches!(mode, DrawMode::Invisible) || size < TINY || !self.page.inflate(1.0, 1.0).contains(origin)
        {
            return false;
        }
        let Paint::Color(color) = &props.paint else { return true };
        let [r, g, b, a] = color.to_rgba().components();
        if a * self.opacity.iter().product::<f32>() < 0.05 {
            return false;
        }
        // Sample above the baseline, inside the letter.
        let inside = origin + kurbo::Vec2::new(size * 0.2, -size * 0.3);
        r.min(g).min(b) < 0.93 || self.dark.iter().any(|area| area.contains(inside))
    }

    fn paint_area(&mut self, area: Rect, props: &DrawProps<'_>, mode: &DrawMode) {
        if !matches!(mode, DrawMode::Fill(_) | DrawMode::FillAndStroke(..)) || self.dark.len() >= MAX_AREAS {
            return;
        }
        let dark = match &props.paint {
            Paint::Color(color) => {
                let [r, g, b, a] = color.to_rgba().components();
                a > 0.5 && 0.2126 * r + 0.7152 * g + 0.0722 * b < 0.7
            }
            Paint::Pattern(_) => true,
        };
        if dark {
            self.dark.push(area);
        }
    }
}

/// The room that a letter takes, in thousandths of the font size. The font says it; the edge of the ink would
/// put a gap after a narrow "1", and "18%" would read "1 8%".
fn advance(glyph: &Glyph<'_>, text: &str) -> f64 {
    if let Glyph::Outline(outline) = glyph {
        let said = outline.advance_width().map_or(0.0, f64::from);
        if said > 0.0 && said <= 3000.0 {
            return said;
        }
        let ink = outline.outline().bounding_box().x1;
        if ink > 0.0 && !text.trim().is_empty() {
            return ink.min(2000.0);
        }
    }
    if text.trim().is_empty() { 250.0 } else { 500.0 }
}

fn font_name(glyph: &Glyph<'_>) -> Option<String> {
    let Glyph::Outline(outline) = glyph else { return None };
    let name = outline.font_data()?.postscript_name?;
    // Embedded subsets carry a random six letter prefix.
    Some(match name.split_once('+') {
        Some((prefix, rest)) if prefix.len() == 6 => rest.to_owned(),
        _ => name,
    })
}

impl<'a> Device<'a> for Collector<'_> {
    fn draw_path(&mut self, path: &BezPath, props: DrawProps<'a>, mode: &DrawMode) {
        self.budget.operation();
        self.paint_area((props.transform * path.clone()).bounding_box(), &props, mode);
    }

    fn push_clip_path(&mut self, _: &ClipPath) {}

    fn push_transparency_group(
        &mut self,
        opacity: f32,
        _: Option<SoftMask<'a>>,
        _: BlendMode,
        _: bool,
        _: bool,
    ) {
        self.opacity.push(opacity);
    }

    fn pop_transparency_group(&mut self) {
        self.opacity.pop();
    }

    fn draw_glyph_run(&mut self, run: &GlyphRun<'_, 'a>, props: DrawProps<'a>, mode: &DrawMode) {
        let font = run.glyphs().first().and_then(|g| font_name(g));
        for glyph in run.glyphs() {
            let transform: Affine = props.transform * glyph.transform();
            let origin = transform * Point::ZERO;
            let size = (transform * Point::new(0.0, 1000.0) - origin).hypot();
            let text = match glyph.as_unicode() {
                Some(BfString::Char(c)) => c.to_string(),
                Some(BfString::String(s)) => s,
                None => {
                    self.found.unmapped += 1;
                    '\u{FFFD}'.to_string()
                }
            };
            self.budget.glyph(text.len());
            if !origin.x.is_finite() || !origin.y.is_finite() || !size.is_finite() {
                continue;
            }
            let right = transform * Point::new(advance(glyph, &text), 0.0);
            let item = Item {
                x: origin.x as f32,
                y: origin.y as f32,
                width: (right.x - origin.x).max(0.0) as f32,
                size: size as f32,
                text,
                font: font.clone(),
            };
            let visible = self.visible(origin, size, &props, mode);
            self.glyph(item, visible);
        }
    }

    fn draw_image(&mut self, image: Image<'a, '_>, props: ImageDrawProps<'a>) {
        self.budget.operation();
        self.found.images += 1;
        let (width, height) = match &image {
            Image::Stencil(i) => (i.width(), i.height()),
            Image::Raster(i) => (i.width(), i.height()),
        };
        // Light text over a picture may well be readable.
        if self.dark.len() < MAX_AREAS {
            let area = Rect::new(0.0, 0.0, f64::from(width), f64::from(height));
            self.dark.push(props.transform.transform_rect_bbox(area));
        }
    }

    fn pop_clip(&mut self) {}

    fn begin_marked_content(&mut self, _: &[u8], properties: Option<&Dict<'_>>) {
        self.depth += 1;
        if self.replacement.is_none()
            && let Some(actual) = properties.and_then(|p| p.get::<PdfString<'_>>(b"ActualText"))
        {
            let text = decode_string(actual.as_bytes());
            self.budget.glyph(text.len());
            self.replacement =
                Some(Replacement { text, depth: self.depth, item: None, glyphs: String::new(), count: 0 });
        }
    }

    fn end_marked_content(&mut self) {
        if self.replacement.as_ref().is_some_and(|r| r.depth == self.depth) {
            self.close_replacement();
        }
        self.depth = self.depth.saturating_sub(1);
    }
}
