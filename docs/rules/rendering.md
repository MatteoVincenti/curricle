# Rendering

- The same `PrintDoc` gives the same bytes. No clock, no system fonts, no network, no random order.
- The PDF declares PDF/A-2a and PDF/UA-1. Text is real text, in reading order, in one column, without headers, footers, icons, text boxes or images.
- Templates choose the look, never the content. A template that moves a section reports it in `reading_order`.
- Every file is read back before the person sees it: two independent readers for the PDF, our reader for the DOCX. Each text must be there, in order, and nothing else may be.
- A character without a glyph is an error, not an empty box.
- Look at the pages: `cargo test -p curricle-render --features preview` builds them, and tests cannot see an ugly page.
- Checks in `ats.rs` declare their basis: `verified` (anyone can reproduce the loss), `documented` (a producer says so, with a source in `docs/research/ats.md`), `heuristic` (our convention). There is no score that promises to pass a filter.
