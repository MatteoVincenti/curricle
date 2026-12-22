// What the three templates share. All text comes from `doc`; nothing of it is ever evaluated.

#let doc = json(sys.inputs.data)

#let ink = rgb("#111111")
#let muted = rgb("#3d3d3d")

#let page-setup(font: none, size: 10.5pt, accent: ink, leading: 0.6em, body) = {
  set document(title: sys.inputs.title, author: doc.name, date: auto)
  set page(
    paper: if doc.paper == "letter" { "us-letter" } else { "a4" },
    margin: (x: sys.inputs.margin-x * 1mm, y: sys.inputs.margin-y * 1mm),
  )
  set text(
    font: font,
    size: size,
    fill: ink,
    lang: doc.lang,
    hyphenate: false,
    ligatures: false,
    fallback: false,
    // Punctuation would otherwise hang into the margin.
    overhang: false,
  )
  set par(justify: false, leading: leading, spacing: leading + 0.35em)
  // The no-break space puts a real space after the bullet in the extracted text.
  set list(marker: text(fill: accent, "•\u{a0}"), body-indent: 0.2em, indent: 0.1em, spacing: leading + 0.12em)
  show heading: set text(hyphenate: false)
  body
}

// A contact wraps only when it is wider than the whole line; a separator never starts a line.
#let contacts(separator) = context {
  let line = page.width - 2 * sys.inputs.margin-x * 1mm
  for (index, contact) in doc.contacts.enumerate() {
    let shown = if contact.href == none { contact.text } else { link(contact.href, contact.text) }
    if measure(shown).width < line * 0.96 { box(shown) } else { shown }
    if index + 1 < doc.contacts.len() [#"\u{a0}"#text(fill: muted, separator) ]
  }
}

// `head` on the left and the dates flush right, on the same line when both fit.
#let dated(head, dates, style: it => it) = {
  head
  if dates != none {
    [ ]
    h(1fr)
    box(style(dates))
  }
}

// The lines that introduce an entry stay together and with the first bullet.
#let entry(block-data, header, gap: 0.9em, after: 0.55em) = {
  let bullets = block-data.bullets
  block(
    breakable: false,
    sticky: bullets.len() > 0,
    width: 100%,
    above: gap,
    below: if bullets.len() > 0 { after } else { gap },
    header,
  )
  if bullets.len() > 0 {
    list(..bullets.map(bullet => [#bullet]))
  }
}

// The present values of `values`, joined.
#let joined(values, separator) = values.filter(v => v != none and v != "").join(separator)

#let sections(entry-block, keywords-block) = {
  for section in doc.sections {
    heading(level: 2, section.title)
    for item in section.blocks {
      if item.type == "text" {
        par(item.text)
      } else if item.type == "entry" {
        entry-block(item)
      } else {
        keywords-block(item)
      }
    }
  }
}

// Inline `label: a, b, c`.
#let keyword-line(item) = par({
  if item.label != "" {
    strong(item.label + ":")
    [ ]
  }
  item.items.join(", ")
})

#let closing(size) = if doc.footer != none {
  block(above: 1.8em, text(size: size, fill: muted, doc.footer))
}
