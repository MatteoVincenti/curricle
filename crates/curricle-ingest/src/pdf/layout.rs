//! From placed glyphs to lines in reading order.

use curricle_core::document::Line;

use super::device::Item;

/// A run of glyphs on one baseline without a wide gap.
#[derive(Debug, Clone)]
struct Segment {
    x: f32,
    y: f32,
    end: f32,
    size: f32,
    text: String,
    font: Option<String>,
}

pub(super) struct Laid {
    pub lines: Vec<Line>,
    pub columns: bool,
}

pub(super) fn lay_out(items: Vec<Item>, page_width: f32) -> Laid {
    let segments = segments(items);
    let (ordered, columns) = match gutter(&segments, page_width) {
        Some(gutter) => (by_columns(segments, gutter), true),
        None => (join_baselines(segments), false),
    };
    let lines = ordered
        .into_iter()
        .map(|s| Line { text: s.text, x: s.x, y: s.y, width: s.end - s.x, size: s.size, font: s.font })
        .collect();
    Laid { lines, columns }
}

fn same_baseline(a: f32, b: f32, size: f32) -> bool {
    (a - b).abs() <= 0.3 * size.max(1.0)
}

/// Cluster by baseline, order by x, and split where the gap is wider than a column gutter.
fn segments(mut items: Vec<Item>) -> Vec<Segment> {
    items.sort_by(|a, b| a.y.total_cmp(&b.y));
    let mut rows: Vec<Vec<Item>> = Vec::new();
    for item in items {
        match rows.last_mut() {
            Some(row) if row.first().is_some_and(|f| same_baseline(f.y, item.y, f.size.max(item.size))) => {
                row.push(item);
            }
            _ => rows.push(vec![item]),
        }
    }
    let mut out = Vec::new();
    for mut row in rows {
        row.sort_by(|a, b| a.x.total_cmp(&b.x));
        out.extend(split_row(row));
    }
    out
}

fn split_row(row: Vec<Item>) -> Vec<Segment> {
    let mut out: Vec<Segment> = Vec::new();
    let mut last: Option<(f32, String)> = None;
    for item in row {
        // Fake bold and fill-plus-stroke draw the same glyph twice.
        if last.as_ref().is_some_and(|(x, text)| (item.x - x).abs() < 0.1 * item.size && *text == item.text) {
            continue;
        }
        last = Some((item.x, item.text.clone()));
        match out.last_mut() {
            Some(segment) if item.x - segment.end <= item.size.max(segment.size) => {
                let gap = item.x - segment.end;
                if gap > 0.18 * item.size && !segment.text.ends_with(' ') && item.text != " " {
                    segment.text.push(' ');
                }
                segment.text.push_str(&item.text);
                segment.end = segment.end.max(item.x + item.width);
                segment.size = segment.size.max(item.size);
            }
            // A lone space never starts a segment.
            _ if item.text.trim().is_empty() => {}
            _ => out.push(Segment {
                x: item.x,
                y: item.y,
                end: item.x + item.width,
                size: item.size,
                text: item.text,
                font: item.font,
            }),
        }
    }
    for segment in &mut out {
        let trimmed = segment.text.trim().to_owned();
        segment.text = trimmed;
    }
    out
}

/// The left edge of a second column, if the page has one.
///
/// Dates aligned to the right also form a column; they are told apart by being narrow and almost
/// always sharing a baseline with text on the left.
fn gutter(segments: &[Segment], page_width: f32) -> Option<f32> {
    // Far more pieces than a written page has; the search below is quadratic.
    if segments.len() > 3000 {
        return None;
    }
    let mut candidates: Vec<f32> =
        segments.iter().map(|s| s.x).filter(|x| (0.25 * page_width..0.75 * page_width).contains(x)).collect();
    candidates.sort_by(f32::total_cmp);
    candidates.dedup_by(|a, b| (*a - *b).abs() < 3.0);
    // More distinct positions than this is not a column layout.
    candidates.truncate(64);
    let mut best: Option<(usize, f32)> = None;
    for edge in candidates {
        let right: Vec<&Segment> = segments.iter().filter(|s| s.x >= edge - 2.0).collect();
        let left: Vec<&Segment> = segments.iter().filter(|s| s.end <= edge - 0.8 * s.size).collect();
        let crossing = segments.len() - right.len() - left.len().min(segments.len() - right.len());
        let aligned = right.iter().filter(|s| (s.x - edge).abs() < 3.0).count();
        if right.len() < 4
            || left.len() < 4
            || crossing * 4 > segments.len()
            || aligned * 10 < right.len() * 6
        {
            continue;
        }
        let mut widths: Vec<f32> = right.iter().map(|s| s.end - s.x).collect();
        widths.sort_by(f32::total_cmp);
        let wide = widths.get(widths.len() / 2).is_some_and(|w| *w >= 0.22 * page_width);
        let alone = right.iter().filter(|r| !left.iter().any(|l| same_baseline(l.y, r.y, r.size))).count();
        if !wide && alone * 10 < right.len() * 4 {
            continue;
        }
        let score = left.len().min(right.len()).saturating_sub(crossing);
        if score > 0 && best.is_none_or(|(s, _)| score > s) {
            best = Some((score, edge));
        }
    }
    best.map(|(_, edge)| edge)
}

/// Full-width lines cut the page into bands; in each band the left column is read first.
fn by_columns(segments: Vec<Segment>, edge: f32) -> Vec<Segment> {
    let mut out = Vec::new();
    let (mut left, mut right) = (Vec::new(), Vec::new());
    for segment in segments {
        if segment.x >= edge - 2.0 {
            right.push(segment);
        } else if segment.end < edge {
            left.push(segment);
        } else {
            out.extend(join_baselines(std::mem::take(&mut left)));
            out.extend(join_baselines(std::mem::take(&mut right)));
            out.push(segment);
        }
    }
    out.extend(join_baselines(left));
    out.extend(join_baselines(right));
    out
}

/// Join segments of one baseline; a tab keeps text on the left apart from text on the right.
fn join_baselines(segments: Vec<Segment>) -> Vec<Segment> {
    let mut out: Vec<Segment> = Vec::new();
    for segment in segments {
        match out.last_mut() {
            Some(line) if same_baseline(line.y, segment.y, line.size.max(segment.size)) => {
                line.text.push(if segment.x - line.end > segment.size { '\t' } else { ' ' });
                line.text.push_str(&segment.text);
                line.end = line.end.max(segment.end);
                line.size = line.size.max(segment.size);
            }
            _ => out.push(segment),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(x: f32, y: f32, text: &str) -> Item {
        Item { x, y, width: 5.0 * text.len() as f32, size: 10.0, text: text.into(), font: None }
    }

    fn texts(items: Vec<Item>) -> Vec<String> {
        lay_out(items, 600.0).lines.into_iter().map(|l| l.text).collect()
    }

    #[test]
    fn spaces_follow_gaps_and_duplicates_vanish() {
        let items =
            vec![item(10.0, 50.0, "a"), item(10.2, 50.0, "a"), item(19.0, 50.0, "b"), item(24.0, 50.0, "c")];
        assert_eq!(texts(items), ["a bc"]);
    }

    #[test]
    fn right_aligned_dates_stay_on_their_line() {
        let items = (0..6)
            .flat_map(|i| {
                let y = 100.0 + 40.0 * i as f32;
                [item(50.0, y, "Engineer at Example"), item(440.0, y, "2020-2022")]
            })
            .collect();
        assert_eq!(texts(items).first().map(String::as_str), Some("Engineer at Example\t2020-2022"));
    }

    #[test]
    fn two_columns_are_read_one_after_the_other() {
        let mut items = vec![item(50.0, 40.0, &"header ".repeat(14))];
        for i in 0..6 {
            let y = 100.0 + 14.0 * i as f32;
            items.push(item(320.0, y, &format!("right column line number {i}")));
            items.push(item(50.0, y, &format!("left column line number {i}")));
        }
        let lines = texts(items);
        assert!(lines[0].starts_with("header"));
        assert!(lines[1..7].iter().all(|l| l.starts_with("left")), "{lines:?}");
        assert!(lines[7..].iter().all(|l| l.starts_with("right")), "{lines:?}");
    }
}
