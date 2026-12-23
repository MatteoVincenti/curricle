# Third parties

## Fonts

Both families are embedded in the program and in the PDFs that it makes.

| Family | Copyright | Licence | Text |
|---|---|---|---|
| Source Sans 3 | Adobe | SIL Open Font License 1.1 | [sourcesans3-OFL.txt](crates/curricle-render/fonts/sourcesans3-OFL.txt) |
| Source Serif 4 | Adobe | SIL Open Font License 1.1 | [sourceserif4-OFL.txt](crates/curricle-render/fonts/sourceserif4-OFL.txt) |

"Source" is a reserved font name of Adobe. The files are unchanged.

## Libraries

The program links about 300 Rust libraries, most of them through [Typst](https://github.com/typst/typst) (Apache-2.0). `deny.toml` lists the licences that we accept, and CI checks each one. `cargo xtask licenses` writes the notices of every linked library into `dist/THIRD-PARTY-LICENSES.txt`, which travels with each archive of the program.

`cssparser`, `selectors` and related crates are under the Mozilla Public License 2.0 and are used unchanged. Their source is on [crates.io](https://crates.io/crates/cssparser).

## Texts used in tests

They are in the repository only, not in the program. The attribution stands at the top of each file.

| Text | Source | Terms |
|---|---|---|
| [onet-en.txt](fixtures/evaluation/writing/onet-en.txt) | O*NET OnLine, U.S. Department of Labor | CC BY 4.0 |
| [esco-it.txt](fixtures/evaluation/writing/esco-it.txt) | ESCO, European Commission | Commission Decision 2011/833/EU |

## Ideas

We studied the public code and documents of several projects before writing ours. No code was copied. They are named, with what we learned, in [docs/research/architecture.md](docs/research/architecture.md) and [docs/research/competitors.md](docs/research/competitors.md).
