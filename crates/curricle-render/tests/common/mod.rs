//! Invented people and companies, and readers of the rendered files.

// Each test file uses its own part of this module.
#![allow(dead_code, unreachable_pub, unused_imports, clippy::unwrap_used)]

use curricle_core::print::{Block, Contact, ContactKind, Paper, PrintDoc, Section, SectionKind, Template};
use curricle_text::Lang;

pub const PAPERS: [Paper; 2] = [Paper::A4, Paper::Letter];
pub const LONG_URL: &str =
    "https://example.com/portfolio/platform/architecture-decisions/2024/database-migration-notes";

fn section(lang: Lang, kind: SectionKind, blocks: Vec<Block>) -> Section {
    Section { kind, title: kind.title(lang).into(), blocks }
}

pub fn entry(title: &str, org: &str, location: &str, dates: &str, bullets: &[&str]) -> Block {
    let some = |s: &str| (!s.is_empty()).then(|| s.to_owned());
    Block::Entry {
        title: title.into(),
        org: some(org),
        location: some(location),
        dates: some(dates),
        bullets: bullets.iter().map(|b| (*b).to_owned()).collect(),
    }
}

fn keywords(label: &str, items: &[&str]) -> Block {
    Block::Keywords { label: label.into(), items: items.iter().map(|i| (*i).to_owned()).collect() }
}

fn contact(kind: ContactKind, text: &str, href: Option<&str>) -> Contact {
    Contact { kind, text: text.into(), href: href.map(str::to_owned) }
}

fn text(t: &str) -> Block {
    Block::Text { text: t.into() }
}

pub fn doc(lang: Lang, template: Template, paper: Paper, name: &str, sections: Vec<Section>) -> PrintDoc {
    PrintDoc {
        lang,
        paper,
        template,
        name: name.into(),
        headline: None,
        contacts: vec![
            contact(
                ContactKind::Email,
                "morgan.sample@example.com",
                Some("mailto:morgan.sample@example.com"),
            ),
            contact(ContactKind::Phone, "+39 02 0000 0000", Some("tel:+390200000000")),
            contact(ContactKind::Location, "Milano, Italia", None),
            contact(ContactKind::Link, "morgan.example.org", Some("https://morgan.example.org")),
        ],
        sections,
        footer: None,
        created: "2026-12-22T10:00:00Z".into(),
    }
}

/// About two pages of a plausible career: what the previews show.
pub fn english(template: Template, paper: Paper) -> PrintDoc {
    let lang = Lang::En;
    let sections = vec![
        section(
            lang,
            SectionKind::Summary,
            vec![text(
                "Platform engineer with eleven years in payments and logistics. I design services that stay up, \
             document the decisions behind them and teach the teams that run them.",
            )],
        ),
        section(
            lang,
            SectionKind::Experience,
            vec![
                entry(
                    "Staff Platform Engineer",
                    "Northwind Ledger Ltd",
                    "Remote",
                    "Mar 2022 – Present",
                    &[
                        "Led the move of 14 services to Kubernetes, cutting monthly infrastructure cost by 30% and raising availability to 99.95%.",
                        "Designed the settlement pipeline that reconciles €1.2 million of daily transactions across four banks.",
                        "Wrote the incident process now used by six teams; median time to recovery fell from 90 to 25 minutes.",
                        "Mentored five engineers, two of whom now lead their own teams.",
                    ],
                ),
                entry(
                    "Senior Software Engineer",
                    "Contoso Freight GmbH",
                    "Hamburg, Germany",
                    "Jun 2018 – Feb 2022",
                    &[
                        "Replaced a nightly batch in C++ with a streaming service in C# on .NET, so that stock levels are current within seconds.",
                        "Built the CI/CD pipeline for 40 repositories and reduced the average build from 26 to 7 minutes.",
                        "Introduced contract tests between the warehouse and billing services.",
                    ],
                ),
                entry(
                    "Software Engineer",
                    "Fabrikam Studio S.r.l.",
                    "Torino, Italy",
                    "Sep 2015 – May 2018",
                    &[
                        "Delivered the booking application used by 300 partner shops.",
                        "Moved the reporting database to PostgreSQL without downtime.",
                    ],
                ),
            ],
        ),
        section(
            lang,
            SectionKind::Skills,
            vec![
                keywords("Languages", &["Rust", "C#", "C++", "TypeScript", "SQL"]),
                keywords(
                    "Platforms and infrastructure",
                    &["Kubernetes", "PostgreSQL", "Kafka", ".NET", "Terraform", "OpenTelemetry", "Linux"],
                ),
                keywords("Practices", &["incident response", "code review", "technical writing"]),
            ],
        ),
        section(
            lang,
            SectionKind::Projects,
            vec![entry(
                "Open ledger checker",
                "",
                "",
                "2023",
                &[LONG_URL, "A command line tool that proves that two ledgers agree."],
            )],
        ),
        section(
            lang,
            SectionKind::Education,
            vec![
                entry(
                    "MSc in Computer Engineering",
                    "Example Polytechnic",
                    "Torino, Italy",
                    "2013 – 2015",
                    &[],
                ),
                entry(
                    "BSc in Computer Science",
                    "University of Example",
                    "Genova, Italy",
                    "2010 – 2013",
                    &[],
                ),
            ],
        ),
        section(
            lang,
            SectionKind::Languages,
            vec![keywords("", &["Italian (native)", "English (C1)", "German (B1)"])],
        ),
    ];
    let mut d = doc(lang, template, paper, "Morgan Sample", sections);
    d.headline = Some("Staff Platform Engineer".into());
    d
}

/// Accents, typographic marks, very long names and more than three pages.
pub fn italian(template: Template, paper: Paper) -> PrintDoc {
    let lang = Lang::It;
    let many: Vec<String> = (1..=25)
        .map(|i| format!("Attività {i}: ho reso più veloce il servizio «pagamenti» — perché così costa il {i}% in meno; àèéìòù ÀÈÉÌÒÙ, budget di 1.200.000 € l’anno."))
        .collect();
    let many: Vec<&str> = many.iter().map(String::as_str).collect();
    let repeated = [
        "Ho guidato la migrazione di 14 servizi a Kubernetes: l’affidabilità è salita al 99,95%.",
        "Documentazione scritta per sei squadre, con esempi in C++, C#, .NET e Node.js (CI/CD, full-stack).",
        "Office efficient workflow: ufficio, affidare, fluido, difficoltà, state-of-the-art customer-facing high-availability.",
    ];
    let mut experience = vec![entry(
        "Responsabile dell’architettura delle piattaforme di pagamento e della qualità del servizio per l’Europa meridionale",
        "Società Esempio di Trasformazione Digitale e Servizi Integrati per la Logistica S.p.A.",
        "San Benedetto del Tronto, Ascoli Piceno, Italia",
        "gen 2021 – presente",
        &many,
    )];
    for i in 1..=14 {
        experience.push(entry(
            &format!("Ingegnera del software {i}"),
            "Fabbrica Inventata S.r.l.",
            "Forlì",
            "mar 2016 – dic 2020",
            &repeated,
        ));
    }
    let sections = vec![
        section(
            lang,
            SectionKind::Summary,
            vec![text("Ingegnera con esperienza nei pagamenti: più affidabilità, meno costi.")],
        ),
        section(lang, SectionKind::Experience, experience),
        section(
            lang,
            SectionKind::Skills,
            vec![
                keywords("Linguaggi", &["Rust", "C#", "C++", "SQL"]),
                keywords(
                    "Un’etichetta molto più lunga della colonna riservata alle etichette",
                    &["Kubernetes", "PostgreSQL"],
                ),
            ],
        ),
        section(lang, SectionKind::Projects, vec![text(LONG_URL), entry("Registro aperto", "", "", "", &[])]),
        section(lang, SectionKind::Other, vec![]),
    ];
    let mut d = doc(
        lang,
        template,
        paper,
        "Maria Antonietta Niccolò D’Àvila-Müller degli Esempi di Castelnuovo",
        sections,
    );
    d.headline = Some("Responsabile delle piattaforme e dell’affidabilità dei servizi di pagamento".into());
    d.contacts.push(contact(ContactKind::Link, LONG_URL, Some(LONG_URL)));
    d.footer =
        Some("Autorizzo il trattamento dei dati personali ai sensi del Regolamento (UE) 2016/679.".into());
    d
}

pub fn squeeze(s: &str) -> String {
    s.chars().filter(|c| !c.is_whitespace()).collect()
}

mod reader {
    use hayro_interpret::hayro_cmap::BfString;
    use hayro_interpret::*;
    use hayro_syntax::object::Dict;
    use kurbo::{Affine, BezPath, Point, Rect, Shape};

    /// A line of glyphs that share a baseline.
    #[derive(Debug)]
    pub struct Line {
        pub text: String,
        /// Left edge of the first glyph.
        pub x: f64,
        pub baseline: f64,
    }

    #[derive(Debug, Default)]
    pub struct Sheet {
        pub width: f64,
        pub height: f64,
        pub lines: Vec<Line>,
        /// Box around all the ink of the glyphs.
        pub ink: Option<Rect>,
    }

    impl<'a> Device<'a> for Sheet {
        fn draw_path(&mut self, _: &BezPath, _: DrawProps<'a>, _: &DrawMode) {}
        fn push_clip_path(&mut self, _: &ClipPath) {}
        fn push_transparency_group(
            &mut self,
            _: f32,
            _: Option<SoftMask<'a>>,
            _: BlendMode,
            _: bool,
            _: bool,
        ) {
        }
        fn draw_image(&mut self, _: Image<'a, '_>, _: ImageDrawProps<'a>) {}
        fn pop_clip(&mut self) {}
        fn pop_transparency_group(&mut self) {}
        fn begin_marked_content(&mut self, _: &[u8], _: Option<&Dict<'_>>) {}
        fn end_marked_content(&mut self) {}
        fn draw_glyph_run(&mut self, run: &font::GlyphRun<'_, 'a>, props: DrawProps<'a>, _: &DrawMode) {
            for glyph in run.glyphs() {
                let place = props.transform * glyph.transform();
                let origin = place * Point::ZERO;
                if let font::Glyph::Outline(outline) = &**glyph {
                    let path = place * outline.outline();
                    if !path.elements().is_empty() {
                        let ink = path.bounding_box();
                        self.ink = Some(self.ink.map_or(ink, |all| all.union(ink)));
                    }
                }
                if self.lines.last().is_none_or(|l| (l.baseline - origin.y).abs() > 2.0) {
                    self.lines.push(Line { text: String::new(), x: origin.x, baseline: origin.y });
                }
                if let Some(line) = self.lines.last_mut() {
                    match glyph.as_unicode() {
                        Some(BfString::Char(c)) => line.text.push(c),
                        Some(BfString::String(s)) => line.text.push_str(&s),
                        None => line.text.push('\u{FFFD}'),
                    }
                }
            }
        }
    }

    /// Glyphs page by page, in PDF coordinates (origin at the bottom left).
    pub fn sheets(data: Vec<u8>) -> Vec<Sheet> {
        let pdf = hayro_syntax::Pdf::new(data).unwrap();
        let cache = InterpreterCache::new();
        pdf.pages()
            .iter()
            .map(|page| {
                let (width, height) = page.render_dimensions();
                let mut sheet = Sheet { width: width.into(), height: height.into(), ..Sheet::default() };
                let mut context = Context::new(
                    Affine::IDENTITY,
                    Rect::new(0., 0., 1., 1.),
                    &cache,
                    pdf.xref(),
                    InterpreterSettings::default(),
                );
                interpret_page(page, &mut context, &mut sheet);
                sheet
            })
            .collect()
    }
}

pub use reader::{Line, Sheet, sheets};

pub fn hayro_text(sheets: &[Sheet]) -> String {
    sheets.iter().flat_map(|s| &s.lines).map(|l| l.text.as_str()).collect::<Vec<_>>().join("\n")
}
