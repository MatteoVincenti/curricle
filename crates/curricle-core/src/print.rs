//! The printable resume: only what an employer may see. Renderers receive this and nothing else.

use curricle_text::Lang;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum Paper {
    #[default]
    A4,
    Letter,
}

/// Visual templates. Each one has its own layout, not only its own colours.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum Template {
    /// One column, sans serif, dates on the right of the job title.
    #[default]
    Classic,
    /// Skills first, denser text, technologies under each position.
    Technical,
    /// Serif, wider margins, room for paragraphs.
    Executive,
}

impl Template {
    pub const ALL: [Template; 3] = [Template::Classic, Template::Technical, Template::Executive];

    pub fn name(self) -> &'static str {
        match self {
            Template::Classic => "classic",
            Template::Technical => "technical",
            Template::Executive => "executive",
        }
    }
}

/// A resume ready to be drawn.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PrintDoc {
    pub lang: Lang,
    pub paper: Paper,
    pub template: Template,
    pub name: String,
    #[serde(default)]
    pub headline: Option<String>,
    pub contacts: Vec<Contact>,
    pub sections: Vec<Section>,
    /// A last line that the person asked for, such as the consent to data processing.
    #[serde(default)]
    pub footer: Option<String>,
    /// RFC 3339 time stored with the resume, so that rendering twice gives the same bytes.
    pub created: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum ContactKind {
    Email,
    Phone,
    Location,
    Link,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Contact {
    pub kind: ContactKind,
    pub text: String,
    /// `https:`, `mailto:` or `tel:` only.
    #[serde(default)]
    pub href: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum SectionKind {
    Summary,
    Skills,
    Experience,
    Projects,
    Education,
    Certifications,
    Languages,
    Volunteering,
    Publications,
    Awards,
    Other,
}

impl SectionKind {
    /// The heading that parsers and readers expect.
    pub fn title(self, lang: Lang) -> &'static str {
        match (self, lang) {
            (SectionKind::Summary, Lang::En) => "Summary",
            (SectionKind::Summary, Lang::It) => "Profilo",
            (SectionKind::Skills, Lang::En) => "Skills",
            (SectionKind::Skills, Lang::It) => "Competenze",
            (SectionKind::Experience, Lang::En) => "Work Experience",
            (SectionKind::Experience, Lang::It) => "Esperienze professionali",
            (SectionKind::Projects, Lang::En) => "Projects",
            (SectionKind::Projects, Lang::It) => "Progetti",
            (SectionKind::Education, Lang::En) => "Education",
            (SectionKind::Education, Lang::It) => "Formazione",
            (SectionKind::Certifications, Lang::En) => "Certifications",
            (SectionKind::Certifications, Lang::It) => "Certificazioni",
            (SectionKind::Languages, Lang::En) => "Languages",
            (SectionKind::Languages, Lang::It) => "Lingue",
            (SectionKind::Volunteering, Lang::En) => "Volunteering",
            (SectionKind::Volunteering, Lang::It) => "Volontariato",
            (SectionKind::Publications, Lang::En) => "Publications",
            (SectionKind::Publications, Lang::It) => "Pubblicazioni",
            (SectionKind::Awards, Lang::En) => "Awards",
            (SectionKind::Awards, Lang::It) => "Riconoscimenti",
            (SectionKind::Other, Lang::En) => "Additional Information",
            (SectionKind::Other, Lang::It) => "Altre informazioni",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Section {
    pub kind: SectionKind,
    pub title: String,
    pub blocks: Vec<Block>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "type", rename_all = "lowercase", deny_unknown_fields)]
pub enum Block {
    /// A paragraph.
    Text { text: String },
    /// A position, a degree, a project.
    Entry {
        title: String,
        #[serde(default)]
        org: Option<String>,
        #[serde(default)]
        location: Option<String>,
        #[serde(default)]
        dates: Option<String>,
        #[serde(default)]
        bullets: Vec<String>,
    },
    /// `label: a, b, c`. The label may be empty.
    Keywords { label: String, items: Vec<String> },
}

impl PrintDoc {
    /// Every visible string, in reading order.
    pub fn strings(&self) -> Vec<&str> {
        self.groups().into_iter().flatten().collect()
    }

    /// The visible strings in reading order. Inside a group each template chooses its own order: some print
    /// the dates before the organisation.
    pub fn groups(&self) -> Vec<Vec<&str>> {
        let mut out = vec![vec![self.name.as_str()]];
        out.extend(self.headline.as_deref().map(|h| vec![h]));
        out.extend(self.contacts.iter().map(|c| vec![c.text.as_str()]));
        for section in &self.sections {
            out.push(vec![&section.title]);
            for block in &section.blocks {
                match block {
                    Block::Text { text } => out.push(vec![text]),
                    Block::Entry { title, org, location, dates, bullets } => {
                        out.push(
                            [Some(title.as_str()), org.as_deref(), location.as_deref(), dates.as_deref()]
                                .into_iter()
                                .flatten()
                                .collect(),
                        );
                        out.extend(bullets.iter().map(|b| vec![b.as_str()]));
                    }
                    Block::Keywords { label, items } => {
                        if !label.is_empty() {
                            out.push(vec![label]);
                        }
                        out.extend(items.iter().map(|i| vec![i.as_str()]));
                    }
                }
            }
        }
        out.extend(self.footer.as_deref().map(|f| vec![f]));
        out
    }

    /// The same content as Markdown, for people and agents to read.
    pub fn markdown(&self) -> String {
        let mut out = format!("# {}\n", self.name);
        if let Some(headline) = &self.headline {
            out += &format!("\n{headline}\n");
        }
        if !self.contacts.is_empty() {
            out += &format!(
                "\n{}\n",
                self.contacts.iter().map(|c| c.text.as_str()).collect::<Vec<_>>().join(" | ")
            );
        }
        for section in &self.sections {
            out += &format!("\n## {}\n", section.title);
            for block in &section.blocks {
                match block {
                    Block::Text { text } => out += &format!("\n{text}\n"),
                    Block::Entry { title, org, location, dates, bullets } => {
                        let place = [org.as_deref(), location.as_deref()]
                            .into_iter()
                            .flatten()
                            .collect::<Vec<_>>()
                            .join(", ");
                        out += &format!("\n### {title}\n");
                        let line = [place.as_str(), dates.as_deref().unwrap_or_default()]
                            .into_iter()
                            .filter(|s| !s.is_empty())
                            .collect::<Vec<_>>()
                            .join(" | ");
                        if !line.is_empty() {
                            out += &format!("\n{line}\n");
                        }
                        if !bullets.is_empty() {
                            out.push('\n');
                        }
                        for bullet in bullets {
                            out += &format!("- {bullet}\n");
                        }
                    }
                    Block::Keywords { label, items } if label.is_empty() => {
                        out += &format!("\n{}\n", items.join(", "))
                    }
                    Block::Keywords { label, items } => {
                        out += &format!("\n**{label}:** {}\n", items.join(", "))
                    }
                }
            }
        }
        if let Some(footer) = &self.footer {
            out += &format!("\n{footer}\n");
        }
        out
    }
}
