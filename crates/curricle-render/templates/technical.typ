#import "lib.typ": *

#let accent = rgb("#0b4a57")

#show: page-setup.with(font: "Source Sans 3", size: 10pt, accent: accent, leading: 0.52em)

#show heading.where(level: 1): it => block(below: 0.75em, text(size: 21pt, weight: 700, fill: accent, it.body))
#show heading.where(level: 2): it => block(
  above: 1.8em,
  below: 0.7em,
  sticky: true,
  width: 100%,
  inset: (bottom: 3pt),
  stroke: (bottom: 0.6pt + accent),
  text(size: 11pt, weight: 700, fill: accent, it.body),
)
#show heading.where(level: 3): it => block(above: 0pt, below: 0pt, text(size: 10pt, weight: 400, it.body))

#heading(level: 1, doc.name)
#if doc.headline != none {
  block(above: 0.75em, below: 0.75em, text(size: 11.5pt, weight: 600, doc.headline))
}
#block(above: 0.75em, text(size: 9.5pt, contacts("|")))

// Labels share a column made with a fixed-width box and a hanging indent, so no table is needed.
// The column fits the longest label of the resume, up to a limit; a longer label runs into its items.
#let limit = 16em

#let labelled-row(item) = context {
  if item.label == "" {
    keyword-line(item)
  } else {
    let space = 0.2em
    let widest = limit.to-absolute()
    let labels = doc.sections.map(s => s.blocks).flatten().filter(b => b.type == "keywords" and b.label != "")
    let widths = labels.map(b => measure(strong(b.label + ":")).width).filter(w => w < widest)
    let column = calc.max(0pt, ..widths) + 1.2em.to-absolute()
    let label = strong(item.label + ":")
    let fits = measure(label).width <= column - space.to-absolute()
    par(hanging-indent: column, {
      if fits { box(width: column - space, label) } else { label }
      [ ]
      item.items.join(", ")
    })
  }
}

#sections(
  item => entry(item, gap: 1.1em, after: 0.68em, {
    if joined((item.title, item.org, item.location, item.dates), "") != none {
      heading(level: 3, dated(
        {
          strong(item.title)
          if item.org != none {
            if item.title != "" [, ]
            item.org
          }
          if item.location != none {
            text(fill: muted, "\u{a0}· " + item.location)
          }
        },
        item.dates,
        style: it => text(size: 9.5pt, fill: muted, it),
      ))
    }
  }),
  labelled-row,
)
#closing(8.8pt)
