#import "lib.typ": *

#let accent = rgb("#17365d")

#show: page-setup.with(font: "Source Sans 3", size: 10.5pt, accent: accent)

#show heading.where(level: 1): it => block(below: 0.9em, text(size: 24pt, weight: 600, fill: accent, it.body))
#show heading.where(level: 2): it => block(
  above: 2.1em,
  below: 0.85em,
  sticky: true,
  text(size: 12.5pt, weight: 700, fill: accent, it.body),
)
#show heading.where(level: 3): it => block(above: 0pt, below: 0pt, text(size: 11pt, weight: 700, it.body))

#heading(level: 1, doc.name)
#if doc.headline != none {
  block(above: 0.9em, below: 0.9em, text(size: 12.5pt, doc.headline))
}
#block(above: 0.9em, text(size: 9.8pt, contacts("·")))

#sections(
  item => entry(item, gap: 1.35em, after: 0.78em, {
    if item.title != "" or item.dates != none {
      heading(level: 3, dated(item.title, item.dates, style: it => text(weight: 400, size: 10pt, fill: muted, it)))
    }
    let place = joined((item.org, item.location), ", ")
    if place != none {
      block(above: 0.55em, text(fill: muted, place))
    }
  }),
  keyword-line,
)
#closing(9pt)
