#import "lib.typ": *

#let accent = rgb("#4a1c2b")

#show: page-setup.with(font: "Source Serif 4", size: 10.5pt, accent: accent, leading: 0.68em)

#show heading.where(level: 1): it => block(
  width: 100%,
  below: 1em,
  align(center, text(size: 25pt, weight: 400, fill: accent, it.body)),
)
// Slight tracking only: wide tracking makes readers of the file see separate letters.
#show heading.where(level: 2): it => block(
  above: 2.5em,
  below: 1.05em,
  sticky: true,
  width: 100%,
  inset: (bottom: 5pt),
  stroke: (bottom: 0.5pt + accent),
  text(size: 12pt, weight: 600, fill: accent, tracking: 0.05em, it.body),
)
#show heading.where(level: 3): it => block(above: 0pt, below: 0pt, text(size: 11pt, weight: 600, it.body))

#heading(level: 1, doc.name)
#if doc.headline != none {
  block(width: 100%, above: 1em, below: 1em, align(center, text(size: 12pt, style: "italic", doc.headline)))
}
#block(width: 100%, above: 1em, below: 1.4em, align(center, text(size: 9.5pt, contacts("·"))))

#sections(
  item => entry(item, gap: 1.6em, after: 0.95em, {
    if item.title != "" or item.dates != none {
      heading(level: 3, dated(item.title, item.dates, style: it => text(weight: 400, size: 10pt, fill: muted, it)))
    }
    let place = joined((item.org, item.location), ", ")
    if place != none {
      block(above: 0.65em, text(style: "italic", fill: accent, place))
    }
  }),
  keyword-line,
)
#closing(9pt)
