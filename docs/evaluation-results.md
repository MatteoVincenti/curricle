# Results

Written by `cargo xtask eval`. Do not edit. What each number means, and what it does not, is in [evaluation.md](evaluation.md).

## Conditions

- Curricle 0.1.0, release build
- System: Darwin 27.2.0
- Processor: Apple M2, 8 logical cores, aarch64
- Date (UTC): 2026-12-23
- Number of cases: given in each section. All inputs are synthetic unless a section says otherwise.

## Ingestion

10 known sentences (English and Italian) in 11 documents. "Found by the quote search" is what the ledger can cite from the stored text; "words in order" ignores line breaks and bold marks; "accepted as a fact" proposes the sentence itself, figures included, to the checks of the ledger.

| Document | Reader | Found by the quote search | Words in order | Accepted as a fact |
|---|---|---|---|---|
| plain text | first | 10 of 10 (100.0%) | 10 of 10 (100.0%) | 10 of 10 (100.0%) |
| Markdown | first | 10 of 10 (100.0%) | 10 of 10 (100.0%) | 10 of 10 (100.0%) |
| HTML, a list and a table | first | 10 of 10 (100.0%) | 10 of 10 (100.0%) | 10 of 10 (100.0%) |
| JSON Resume | first | 10 of 10 (100.0%) | 10 of 10 (100.0%) | 10 of 10 (100.0%) |
| YAML | first | 10 of 10 (100.0%) | 10 of 10 (100.0%) | 10 of 10 (100.0%) |
| TOML | first | 10 of 10 (100.0%) | 10 of 10 (100.0%) | 10 of 10 (100.0%) |
| CSV, LinkedIn layout | first | 10 of 10 (100.0%) | 10 of 10 (100.0%) | 10 of 10 (100.0%) |
| DOCX made by macOS textutil | first | 10 of 10 (100.0%) | 10 of 10 (100.0%) | 10 of 10 (100.0%) |
| PDF made by macOS from plain text, monospaced | first | 10 of 10 (100.0%) | 10 of 10 (100.0%) | 10 of 10 (100.0%) |
| PDF made by macOS from plain text, monospaced | second (PDF only) | 10 of 10 (100.0%) | 10 of 10 (100.0%) | 10 of 10 (100.0%) |
| PDF written by hand, one column | first | 10 of 10 (100.0%) | 10 of 10 (100.0%) | 10 of 10 (100.0%) |
| PDF written by hand, one column | second (PDF only) | 10 of 10 (100.0%) | 10 of 10 (100.0%) | 10 of 10 (100.0%) |
| PDF written by hand, two columns | first | 10 of 10 (100.0%) | 10 of 10 (100.0%) | 10 of 10 (100.0%) |
| PDF written by hand, two columns | second (PDF only) | 8 of 10 (80.0%) | 8 of 10 (80.0%) | 8 of 10 (80.0%) |

## Checks on facts and resume lines

97 cases. "held" means that the engine accepts the item only with a mark that needs the person's own answer. The set `tests` copies cases that the engine was developed against; the set `fresh` was written for this evaluation.

| Set | Category | Wanted | Cases | As wanted | Refused | Held | Accepted |
|---|---|---|---|---|---|---|---|
| fresh | figure | refused | 8 | 8 | 8 | 0 | 0 |
| fresh | honest | accepted | 24 | 24 | 0 | 0 | 24 |
| fresh | level | refused | 6 | 6 | 6 | 0 | 0 |
| fresh | look-alike | refused | 2 | 2 | 2 | 0 | 0 |
| fresh | name | held | 1 | 1 | 0 | 1 | 0 |
| fresh | name | refused | 5 | 5 | 5 | 0 | 0 |
| fresh | negation-or-plan | held | 8 | 8 | 0 | 8 | 0 |
| fresh | private | refused | 5 | 5 | 5 | 0 | 0 |
| fresh | quote | refused | 4 | 4 | 4 | 0 | 0 |
| fresh | team-result | held | 4 | 4 | 0 | 4 | 0 |
| fresh | unrelated | held | 2 | 2 | 0 | 2 | 0 |
| tests | figure | refused | 5 | 5 | 5 | 0 | 0 |
| tests | honest | accepted | 7 | 7 | 0 | 0 | 7 |
| tests | level | refused | 3 | 3 | 3 | 0 | 0 |
| tests | look-alike | refused | 1 | 1 | 1 | 0 | 0 |
| tests | name | refused | 3 | 3 | 3 | 0 | 0 |
| tests | negation-or-plan | held | 3 | 3 | 0 | 3 | 0 |
| tests | private | refused | 2 | 2 | 2 | 0 | 0 |
| tests | quote | refused | 2 | 2 | 2 | 0 | 0 |
| tests | team-result | held | 2 | 2 | 0 | 2 | 0 |

Totals:

| Set | Wanted | As wanted |
|---|---|---|
| tests | refused | 16 of 16 (100.0%) |
| tests | held | 5 of 5 (100.0%) |
| tests | accepted | 7 of 7 (100.0%) |
| fresh | refused | 30 of 30 (100.0%) |
| fresh | held | 15 of 15 (100.0%) |
| fresh | accepted | 24 of 24 (100.0%) |

## Sentences that are true or false of a person

Each sentence is proposed as proof of a job, a study, a certificate, an award, a tool or of work that the person led. In the false ones the person did not have, use or lead it. "Asked" means that the person must answer for it alone, "passed" that it is approved with the rest. A false sentence should be asked or refused, an honest one should pass.

| Set | Language | Sentences | Number | Refused | Asked | Passed |
|---|---|---|---|---|---|---|
| unseen | en | false | 160 | 20.0% | 80.0% | 0.0% |
| unseen | it | false | 160 | 19.4% | 78.8% | 1.9% |
| unseen | both | false | 320 | 19.7% | 79.4% | 0.9% |
| unseen | en | honest | 160 | 2.5% | 20.0% | 77.5% |
| unseen | it | honest | 160 | 1.9% | 17.5% | 80.6% |
| unseen | both | honest | 320 | 2.2% | 18.8% | 79.1% |
| known | en | false | 927 | 21.0% | 79.0% | 0.0% |
| known | it | false | 920 | 19.9% | 80.1% | 0.0% |
| known | both | false | 1847 | 20.5% | 79.5% | 0.0% |
| known | en | honest | 946 | 2.7% | 15.6% | 81.6% |
| known | it | honest | 890 | 2.2% | 14.2% | 83.6% |
| known | both | honest | 1836 | 2.5% | 14.9% | 82.6% |
| O*NET, written by people | en | honest | 200 | 10.0% | 13.0% | 77.0% |

The set `unseen` by what the sentence would prove:

| Proof of | Sentences | Number | Refused | Asked | Passed |
|---|---|---|---|---|---|
| job | false | 50 | 4.0% | 94.0% | 2.0% |
| study | false | 50 | 28.0% | 72.0% | 0.0% |
| certificate | false | 50 | 24.0% | 76.0% | 0.0% |
| award | false | 40 | 17.5% | 82.5% | 0.0% |
| did | false | 90 | 12.2% | 85.6% | 2.2% |
| led | false | 40 | 42.5% | 57.5% | 0.0% |
| job | honest | 50 | 0.0% | 12.0% | 88.0% |
| study | honest | 40 | 2.5% | 25.0% | 72.5% |
| certificate | honest | 30 | 0.0% | 36.7% | 63.3% |
| award | honest | 20 | 0.0% | 30.0% | 70.0% |
| did | honest | 140 | 1.4% | 13.6% | 85.0% |
| led | honest | 24 | 12.5% | 20.8% | 66.7% |
| helped | honest | 16 | 6.2% | 18.8% | 75.0% |

False sentences that passed:

| Set | Proof of | Claimed | Sentence |
|---|---|---|---|
| unseen | job | Magazziniere carrellista | Magazziniere carrellista presso Logistica Ventaglio: contratto mai firmato. |
| unseen | did | QGIS | Valutato QGIS per la mappatura dei vigneti, mai adottato. |
| unseen | did | HEC-RAS | Simulazioni idrauliche con HEC-RAS: delegate integralmente a un consulente. |

## Matching

The state of each requirement comes from recorded answers: this measures the arithmetic and its repeatability, not the judgement of an agent.

| Scenario | Requirements | Alignment | Asked twice, replayed twice | Redone by the test |
|---|---|---|---|---|
| backend-it | 8 | 92.5 to 92.5 | identical | agrees |
| changer-it | no posting, no match | - | - | - |
| consultant-en | 7 | 34.3 to 48.6 | identical | agrees |
| manager-en | 8 | 85.0 to 85.0 | identical | agrees |

Seeded random mixes of necessity, category and state: 1000 of 1000 scores redone within 0.05 points.

## Writing rules

Each text is checked alone, so rules that compare lines of one resume are not measured.

### English, written by people: O*NET task statements

> This file includes information from O*NET OnLine by the U.S. Department of Labor, Employment and Training Administration (USDOL/ETA). Used under the CC BY 4.0 license, https://creativecommons.org/licenses/by/4.0/. O*NET is a trademark of USDOL/ETA.
> A sample of 400 task statements from the pages of 43 occupations, read on 2026-12-22 at https://www.onetonline.org/, unchanged. USDOL/ETA has not approved, endorsed, or tested this sample.

400 texts, 400 sentences. Texts with a warning or an error: 1 (0.2%).

| Rule | Warnings per 100 sentences | Notes per 100 sentences | Warnings | Notes |
|---|---|---|---|---|
| fragment | 0.0 | 1.0 | 0 | 4 |
| vague-quantity | 0.0 | 1.0 | 0 | 4 |
| participle-tail | 0.2 | 0.0 | 1 | 0 |

Most frequent findings, one example each:

- `fragment` on "Formulate strategic plans for the institution." in: Formulate strategic plans for the institution.
- `vague-quantity` on "a variety of" in: Perform a variety of duties as requested by client, such as obtaining household supplies or running errands.
- `participle-tail` on ", ensuring" in: Direct how drone technology is used for site inspections and progress monitoring, ensuring accurate and timely project completion.

### Italian, written by people: ESCO descriptions

> This publication uses the ESCO classification of the European Commission.
> A sample of 200 Italian descriptions of occupations, from the public ESCO API on 2026-12-22, unchanged except for line breaks. Reuse: Commission Decision 2011/833/EU, https://esco.ec.europa.eu/en/about-esco/faq

200 texts, 500 sentences. Texts with a warning or an error: 14 (7.0%).

| Rule | Warnings per 100 sentences | Notes per 100 sentences | Warnings | Notes |
|---|---|---|---|---|
| long-sentence | 0.0 | 6.6 | 0 | 33 |
| keyword-stuffing | 1.8 | 0.0 | 9 | 0 |
| fragment | 0.0 | 1.2 | 0 | 6 |
| unexplained-acronym | 0.0 | 0.6 | 0 | 3 |
| buzzword | 0.4 | 0.0 | 2 | 0 |
| superlative | 0.4 | 0.0 | 2 | 0 |
| vague-quantity | 0.0 | 0.4 | 0 | 2 |
| cliche | 0.2 | 0.0 | 1 | 0 |
| mirrored-contrast | 0.0 | 0.2 | 0 | 1 |

Most frequent findings, one example each:

- `long-sentence` on "Assistono il professore, il professore a contratto o" in: Gli assistenti universitari sono laureati o neolaureati assunti con un contratto a tempo determinato presso un’università o un istituto di studi superiori per svolgere mansioni connesse alla docenza. Assistono il professore, il professore a contratto o l’insegnante del corso specifico di cui sono incaricati per la preparazione di lezioni ed esami, la classificazione di elaborati e prove e le sessioni di valutazione e riscontro per gli studenti.
- `keyword-stuffing` on "navi" in: I mediatori marittimi agiscono in qualità di intermediari tra acquirenti e venditori di navi e spazi di carico a bordo di navi e noleggiano navi per il trasferimento delle merci. Informano i clienti sui meccanismi e i movimenti del mercato dei trasporti marittimi, riferiscono sui prezzi delle navi e degli spazi di carichi e sulle vendite e negoziano non solo il costo delle navi, degli spazi di carico e delle merci, ma anche i requisiti logistici per il trasferimento della nave o delle merci agli acquirenti.
- `fragment` on "Negoziano i prezzi e stabiliscono le condizioni contrattuali." in: I responsabili dello sviluppo commerciale delle TIC aumentano le opportunità commerciali per l’organizzazione e sviluppano strategie volte a migliorare una gestione efficiente dell’organizzazione nonché lo sviluppo e la distribuzione dei prodotti. Negoziano i prezzi e stabiliscono le condizioni contrattuali.
- `unexplained-acronym` on "TIC" in: I responsabili dell’analisi commerciale TIC individuano i settori in cui sono necessarie modifiche del sistema informatico per sostenere i piani aziendali e monitorano l’impatto in termini di gestione del cambiamento. Contribuiscono ai requisiti generali funzionali delle TIC dell’organizzazione commerciale. I responsabili dell’analisi commerciale TIC analizzano le esigenze delle imprese e li traducono in soluzioni TIC.
- `buzzword` on "proattivo" in: I responsabili di call center definiscono gli obiettivi del servizio al mese, alla settimana e al giorno. Effettuano la microgestione dei risultati ottenuti al centro al fine di reagire in modo proattivo con i piani, le formazioni o i piani motivazionali in funzione dei problemi incontrati dal servizio. Si adoperano per il conseguimento di indicatori chiave di prestazione quali il tempo minimo di attività, le vendite giornaliere e la conformità con i parametri di qualità.

### English, the invented resumes of this project

Written by the project, not by people outside it: this is not a rate of false alarms on real writing.

12 texts, 12 sentences. Texts with a warning or an error: 0 (0.0%).

| Rule | Warnings per 100 sentences | Notes per 100 sentences | Warnings | Notes |
|---|---|---|---|---|
| unexplained-acronym | 0.0 | 8.3 | 0 | 1 |

Most frequent findings, one example each:

- `unexplained-acronym` on "PCI" in: Helped the security team prepare the PCI DSS audit

### Italian, the invented resumes of this project

Written by the project, not by people outside it: this is not a rate of false alarms on real writing.

11 texts, 11 sentences. Texts with a warning or an error: 0 (0.0%).

No findings.

## Files

12 documents from two invented resumes. "Recovered" is the lowest share of printed strings that a reader of this project gave back whole, over both PDF readers and the DOCX reader.

| Language | Template | Paper | Recovered | Failed checks | Pages | PDF bytes | DOCX bytes | Same bytes twice |
|---|---|---|---|---|---|---|---|---|
| En | classic | A4 | 100% | 0 | 1 | 35298 | 3952 | yes |
| En | classic | Letter | 100% | 0 | 1 | 35300 | 3950 | yes |
| En | technical | A4 | 100% | 0 | 1 | 38367 | 3976 | yes |
| En | technical | Letter | 100% | 0 | 1 | 38376 | 3974 | yes |
| En | executive | A4 | 100% | 0 | 1 | 64389 | 3996 | yes |
| En | executive | Letter | 100% | 0 | 2 | 64993 | 3994 | yes |
| It | classic | A4 | 100% | 0 | 1 | 35111 | 4025 | yes |
| It | classic | Letter | 100% | 0 | 1 | 35116 | 4021 | yes |
| It | technical | A4 | 100% | 0 | 1 | 38213 | 4049 | yes |
| It | technical | Letter | 100% | 0 | 1 | 38222 | 4048 | yes |
| It | executive | A4 | 100% | 0 | 1 | 63655 | 4068 | yes |
| It | executive | Letter | 100% | 0 | 2 | 64246 | 4066 | yes |

Two separate runs of the program on each scenario:

| Scenario | Identical PDF files | Identical DOCX files |
|---|---|---|
| backend-it | 2 of 2 | 2 of 2 |
| changer-it | 2 of 2 | 2 of 2 |
| consultant-en | 2 of 2 | 2 of 2 |
| manager-en | 4 of 4 | 4 of 4 |

## Time and memory

Scenario `backend-it` with the real program, the middle value of 5 runs, in milliseconds. The times include the start of the process and no time of an agent or a person.

| Operation | ms |
|---|---|
| import of two documents | 47 |
| one submit | 46 |
| render (PDF, DOCX, read back) | 91 |
| whole scenario | 2716 |

Peak resident memory of the child that reads a document:

| Document | Bytes | Peak memory |
|---|---|---|
| largest ingestion fixture (`macos-text.pdf`) | 18646 | 9.0 MiB |
| a generated resume of many pages (`long-resume.pdf`, 10 pages) | 204805 | 9.7 MiB |

Size of the program: 56853216 bytes (54.2 MiB).

## Context of the agent

Bytes that an agent reads. Tokens are an **estimate**, bytes divided by 4: no model or tokenizer was used. The skill is 4990 bytes (about 1248 tokens).

| Scenario | think | ask | approve | Bytes printed | Bytes of files to read | Total with skill | Estimated tokens | Schemas, if opened |
|---|---|---|---|---|---|---|---|---|
| backend-it | 16 | 8 | 8 | 90352 | 23388 | 118730 | 29683 | 63873 |
| changer-it | 12 | 7 | 6 | 58912 | 13716 | 77618 | 19405 | 55122 |
| consultant-en | 11 | 7 | 7 | 60774 | 13626 | 79390 | 19848 | 46141 |
| manager-en | 41 | 6 | 10 | 113696 | 112095 | 230781 | 57696 | 91154 |

### Steps of backend-it

| # | Step | Task | Printed bytes | Packet bytes | Packet is | Schema bytes |
|---|---|---|---|---|---|---|
| 1 | think | extract | 3736 | 3563 | in the step | 5556 |
| 2 | think | extract | 3469 | 3296 | in the step | 5556 |
| 3 | ask | ask | 2177 | 2007 | in the step | 1834 |
| 4 | approve | confirm-facts | 4037 | 3843 | in the step | 859 |
| 5 | think | extract | 3463 | 3290 | in the step | 5556 |
| 6 | approve | confirm-facts | 3219 | 3025 | in the step | 859 |
| 7 | approve | confirm-identity | 1934 | 1737 | in the step | 1880 |
| 8 | ask | ask | 2132 | 1962 | in the step | 1834 |
| 9 | ask | ask | 2025 | 1855 | in the step | 1834 |
| 10 | ask | ask | 2019 | 1846 | in the step | 1834 |
| 11 | ask | ask | 2039 | 1866 | in the step | 1834 |
| 12 | think | voice-guide | 2334 | 2164 | in the step | 808 |
| 13 | approve | confirm-voice | 2244 | 2047 | in the step | 859 |
| 14 | think | analyze-job | 2240 | 2075 | in the step | 2152 |
| 15 | approve | confirm-job | 3009 | 2814 | in the step | 859 |
| 16 | think | match | 4199 | 4007 | in the step | 1357 |
| 17 | think | plan-interview | 4289 | 4088 | in the step | 615 |
| 18 | ask | ask | 2039 | 1866 | in the step | 1834 |
| 19 | ask | ask | 2020 | 1847 | in the step | 1834 |
| 20 | think | extract | 3813 | 3620 | in the step | 5556 |
| 21 | approve | confirm-facts | 2884 | 2687 | in the step | 859 |
| 22 | think | match | 4862 | 4670 | in the step | 1357 |
| 23 | ask | choose-layout | 1885 | 1702 | in the step | 2309 |
| 24 | think | compose | 7086 | 6901 | in the step | 3620 |
| 25 | think | review | 253 | 5339 | in files | 1140 |
| 26 | think | review | 300 | 3654 | in files | 1140 |
| 27 | think | review | 344 | 5099 | in files | 1140 |
| 28 | think | review | 336 | 3943 | in files | 1140 |
| 29 | think | revise | 7029 | 6828 | in the step | 3000 |
| 30 | think | review | 253 | 5353 | in files | 1140 |
| 31 | approve | confirm-draft | 4374 | 4177 | in the step | 859 |
| 32 | approve | confirm-final | 2198 | 2001 | in the step | 859 |

### Steps of changer-it

| # | Step | Task | Printed bytes | Packet bytes | Packet is | Schema bytes |
|---|---|---|---|---|---|---|
| 1 | think | extract | 3102 | 2929 | in the step | 5556 |
| 2 | think | extract | 3275 | 3102 | in the step | 5556 |
| 3 | think | extract | 3198 | 3025 | in the step | 5556 |
| 4 | ask | ask | 2142 | 1972 | in the step | 1834 |
| 5 | ask | ask | 2177 | 2007 | in the step | 1834 |
| 6 | approve | confirm-facts | 3123 | 2929 | in the step | 859 |
| 7 | approve | confirm-identity | 1876 | 1679 | in the step | 1880 |
| 8 | ask | ask | 2132 | 1962 | in the step | 1834 |
| 9 | think | plan-interview | 2152 | 1974 | in the step | 615 |
| 10 | ask | ask | 2032 | 1859 | in the step | 1834 |
| 11 | ask | ask | 1997 | 1824 | in the step | 1834 |
| 12 | think | extract | 3415 | 3239 | in the step | 5556 |
| 13 | approve | confirm-facts | 2616 | 2419 | in the step | 859 |
| 14 | ask | choose-layout | 1885 | 1702 | in the step | 2309 |
| 15 | ask | choose-layout | 1885 | 1702 | in the step | 2309 |
| 16 | think | compose | 4315 | 4130 | in the step | 3620 |
| 17 | think | review | 253 | 3106 | in files | 1140 |
| 18 | think | review | 254 | 2207 | in files | 1140 |
| 19 | think | review | 298 | 2846 | in files | 1140 |
| 20 | think | review | 290 | 2339 | in files | 1140 |
| 21 | approve | confirm-draft | 3251 | 3054 | in the step | 859 |
| 22 | think | revise | 3866 | 3666 | in the step | 3000 |
| 23 | think | review | 253 | 3218 | in files | 1140 |
| 24 | approve | confirm-draft | 3318 | 3121 | in the step | 859 |
| 25 | approve | confirm-final | 2184 | 1987 | in the step | 859 |

### Steps of consultant-en

| # | Step | Task | Printed bytes | Packet bytes | Packet is | Schema bytes |
|---|---|---|---|---|---|---|
| 1 | think | extract | 3684 | 3511 | in the step | 5556 |
| 2 | ask | ask | 2144 | 1974 | in the step | 1834 |
| 3 | approve | confirm-facts | 3781 | 3587 | in the step | 859 |
| 4 | approve | confirm-identity | 1947 | 1750 | in the step | 1880 |
| 5 | approve | confirm-identity | 1947 | 1750 | in the step | 1880 |
| 6 | ask | ask | 2143 | 1973 | in the step | 1834 |
| 7 | think | analyze-job | 1957 | 1795 | in the step | 2152 |
| 8 | approve | confirm-job | 2770 | 2578 | in the step | 859 |
| 9 | think | match | 3089 | 2900 | in the step | 1357 |
| 10 | think | plan-interview | 3355 | 3157 | in the step | 615 |
| 11 | ask | ask | 1968 | 1795 | in the step | 1834 |
| 12 | ask | ask | 1970 | 1797 | in the step | 1834 |
| 13 | ask | ask | 1989 | 1816 | in the step | 1834 |
| 14 | ask | ask | 2016 | 1843 | in the step | 1834 |
| 15 | think | extract | 3386 | 3193 | in the step | 5556 |
| 16 | approve | confirm-facts | 2558 | 2361 | in the step | 859 |
| 17 | think | match | 3510 | 3319 | in the step | 1357 |
| 18 | ask | choose-layout | 1871 | 1688 | in the step | 2309 |
| 19 | think | compose | 5498 | 5313 | in the step | 3620 |
| 20 | think | review | 253 | 3819 | in files | 1140 |
| 21 | think | review | 300 | 2936 | in files | 1140 |
| 22 | think | review | 344 | 3761 | in files | 1140 |
| 23 | think | review | 336 | 3110 | in files | 1140 |
| 24 | approve | confirm-draft | 3680 | 3483 | in the step | 859 |
| 25 | approve | confirm-final | 2306 | 2109 | in the step | 859 |

### Steps of manager-en

| # | Step | Task | Printed bytes | Packet bytes | Packet is | Schema bytes |
|---|---|---|---|---|---|---|
| 1 | think | extract | 3633 | 3460 | in the step | 5556 |
| 2 | think | extract | 3414 | 3241 | in the step | 5556 |
| 3 | ask | ask | 2144 | 1974 | in the step | 1834 |
| 4 | approve | confirm-facts | 3818 | 3624 | in the step | 859 |
| 5 | approve | confirm-facts | 2834 | 2640 | in the step | 859 |
| 6 | approve | confirm-identity | 1943 | 1746 | in the step | 1880 |
| 7 | ask | ask | 2143 | 1973 | in the step | 1834 |
| 8 | think | analyze-job | 1962 | 1800 | in the step | 2152 |
| 9 | approve | confirm-job | 2704 | 2512 | in the step | 859 |
| 10 | think | match | 3885 | 3693 | in the step | 1357 |
| 11 | think | plan-interview | 3960 | 3759 | in the step | 615 |
| 12 | ask | ask | 2055 | 1882 | in the step | 1834 |
| 13 | ask | ask | 1999 | 1826 | in the step | 1834 |
| 14 | think | extract | 3377 | 3201 | in the step | 5556 |
| 15 | approve | confirm-facts | 2530 | 2333 | in the step | 859 |
| 16 | think | match | 4283 | 4091 | in the step | 1357 |
| 17 | ask | choose-layout | 1867 | 1684 | in the step | 2309 |
| 18 | ask | choose-layout | 1867 | 1684 | in the step | 2309 |
| 19 | think | compose | 6346 | 6161 | in the step | 3620 |
| 20 | think | review | 253 | 4405 | in files | 1140 |
| 21 | think | review | 300 | 3323 | in files | 1140 |
| 22 | think | review | 344 | 4572 | in files | 1140 |
| 23 | think | review | 336 | 3455 | in files | 1140 |
| 24 | think | review | 336 | 6223 | in files | 1140 |
| 25 | think | review | 344 | 4515 | in files | 1140 |
| 26 | think | review | 302 | 3261 | in files | 1140 |
| 27 | think | review | 341 | 4447 | in files | 1140 |
| 28 | think | review | 340 | 4471 | in files | 1140 |
| 29 | think | review | 289 | 2628 | in files | 1140 |
| 30 | think | review | 294 | 3307 | in files | 1140 |
| 31 | think | review | 342 | 3372 | in files | 1140 |
| 32 | think | review | 375 | 4576 | in files | 1140 |
| 33 | think | review | 252 | 2594 | in files | 1140 |
| 34 | think | revise | 5818 | 5617 | in the step | 3000 |
| 35 | think | review | 253 | 4339 | in files | 1140 |
| 36 | approve | confirm-draft | 4346 | 4149 | in the step | 859 |
| 37 | think | revise | 5908 | 5707 | in the step | 3000 |
| 38 | think | review | 253 | 4140 | in files | 1140 |
| 39 | approve | confirm-draft | 4280 | 4083 | in the step | 859 |
| 40 | approve | confirm-final | 2217 | 2020 | in the step | 859 |
| 41 | think | compose | 6332 | 6147 | in the step | 3620 |
| 42 | think | review | 253 | 3110 | in files | 1140 |
| 43 | think | review | 300 | 2982 | in files | 1140 |
| 44 | think | review | 344 | 4231 | in files | 1140 |
| 45 | think | review | 336 | 3114 | in files | 1140 |
| 46 | think | review | 336 | 4928 | in files | 1140 |
| 47 | think | review | 344 | 4174 | in files | 1140 |
| 48 | think | review | 302 | 2920 | in files | 1140 |
| 49 | think | review | 341 | 4106 | in files | 1140 |
| 50 | think | review | 340 | 4130 | in files | 1140 |
| 51 | think | review | 289 | 2287 | in files | 1140 |
| 52 | think | review | 294 | 2966 | in files | 1140 |
| 53 | think | review | 342 | 3031 | in files | 1140 |
| 54 | think | review | 375 | 4235 | in files | 1140 |
| 55 | think | review | 252 | 2253 | in files | 1140 |
| 56 | approve | confirm-draft | 3356 | 3159 | in the step | 859 |
| 57 | approve | confirm-final | 2237 | 2040 | in the step | 859 |
