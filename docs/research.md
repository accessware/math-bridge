# Research record

This document records the background research for MathBridge: the
specifications that define the notations it translates, the existing
software that translates braille mathematics, the Rust libraries that were
evaluated, and the licence terms of each of them. The research date is
2026-12-11. Every URL was accessed on that date unless a snapshot date is
given.

Each statement belongs to one of four classes.

- **Verified.** The URL was fetched, or the downloaded file was read, on the
  research date, and the stated fact was seen in it. A statement with no
  marker is verified.
- **Verified from archive.** The live page refused automated access, and an
  Internet Archive snapshot of the stated date was read instead. The current
  wording of the live page is not confirmed.
- **Snippet only.** The fact was seen only in a search-engine excerpt. It is
  a lead, not a fact.
- **Unverified.** The URL did not resolve, the site blocked automated
  clients, or the fact could not be confirmed from any source that could be
  read. A search that found nothing is reported as "not found", which is
  also unverified, because it does not show that the thing is absent.

Quotations are verbatim. Paragraphs that begin "Reading" are a practical
interpretation of licence terms, not legal advice. Statements about MathCAT
that are marked "checkout" were read from a local clone of its repository,
which was not built or run.

Contents: [Authoritative specifications](#authoritative-specifications),
[MathCAT](#mathcat), [Desmos's Abraham](#desmoss-abraham), [Other systems
and the limits of braille mathematics
input](#other-systems-and-the-limits-of-braille-mathematics-input), [Rust
libraries](#rust-libraries), [Licensing summary](#licensing-summary), and
[What the project decided](#what-the-project-decided).

## Authoritative specifications

### Nemeth Code

The Nemeth Code is published by the Braille Authority of North America
(BANA) and printed by the American Printing House for the Blind (APH). BANA
distributes it as PDF and as BRF files, which are text files of Braille
ASCII (see [Braille encodings](#braille-encodings)).

| Document | Edition and date | Location | Copyright holder and terms |
|---|---|---|---|
| "The Nemeth Braille Code for Mathematics and Science Notation 2022" | The current edition. Copyright year 2022, released 2024-02-06, files labelled "updated April 2025". 498 PDF pages: Rules 1 to 26 and Appendices A to D. | Landing page <https://www.brailleauthority.org/nemeth-code>, PDF <https://www.brailleauthority.org/sites/default/files/2025-01/Nemeth_2022_3.pdf>, and BRF archive (31 files) <https://www.brailleauthority.org/sites/default/files/Nemeth/Nemeth2022BRF.zip> | BANA. "© 2022 by The Braille Authority of North America. All Rights reserved. This material may be duplicated, but not altered or sold." |
| "Nemeth Braille Code 2022 Errata" | Approved October 2025. The landing page says it incorporates the August 2024 errata. | PDF <https://www.brailleauthority.org/sites/default/files/2026-08/Errata%20Nemeth%20Code%202022%20Approved%2010-2025.pdf> and BRF <https://www.brailleauthority.org/sites/default/files/2026-03/Errata%20Nemeth%20code%202022%20Approved%2010-2025.BRF> | BANA. No separate terms were recorded. An older file, <https://www.brailleauthority.org/sites/default/files/Nemeth/Errata_Nemeth_2022.pdf>, is still online, and its contents were not inspected (unverified). |
| "The Nemeth Braille Code for Mathematics and Science Notation, 1972 Revision" | Adopted 1972-01-20. The scanned copy is an APH printing of 1987. Rules I to XXV (sections 1 to 195), Appendices A and B, and an index. Superseded by the 2022 edition. | Legacy page <https://www.brailleauthority.org/node/144>, PDF (a scan of 258 pages with no text layer) <https://www.brailleauthority.org/sites/default/files/Nemeth/nemeth1972.pdf>, and BRF archive <https://www.brailleauthority.org/sites/default/files/Nemeth/nemeth1972.zip> | APH is the publisher, and BANA hosts the files. No copyright notice appears on the scanned title page, the contents page, or the BRF title page, so the terms are not stated (unverified). |
| 2007 Update to the 1972 Revision | BANA Mathematics Braille Technical Committee, effective 2008-01-01, 25 pages. It is the only consolidated update. | The live BANA URL returns 404 (unverified). Archived copy: <http://web.archive.org/web/20220705212053/http://brailleauthority.org/update07/updates07_10-9-13/Nemeth2007update.pdf> | BANA. No licence statement was seen. |
| Per-rule updates to the 1972 Revision, 2010 to 2015 | Separate files for single sections, among them Rule XIV section 86c (2013), Rule XIX section 134 (2014), Rule XXIV section 184 (2014), and Rule VIII section 54 (2015). All are superseded by the 2022 edition. | Listed on <https://www.brailleauthority.org/node/144> | BANA. No licence statement was seen. |
| "Guidance for Transcription Using the Nemeth Code within UEB Contexts" | Approved and revised April 2018, posted 2018-08-19, 21 pages. UEB is Unified English Braille. Superseded by Rule 4, "Code Switching", of the 2022 edition. | <https://www.brailleauthority.org/node/235> and PDF <https://www.brailleauthority.org/ueb/nemeth-guidance/Nemeth%20Guidance%20Final.pdf> | BANA. The document has no copyright or licence statement. |
| "Chemical Notation Using the Nemeth Braille Code 2023" | Approved April 2023, with errata of September 2025. | Linked from <https://www.brailleauthority.org/nemeth-code> (the PDF URLs were not individually checked) | BANA. Terms were not recorded. |

The landing page says of the 2022 edition: "This document replaces the 1972
edition, as well as any updates and provisional guidance previously
published by BANA." BANA's release announcement
(<https://www.brailleauthority.org/sites/default/files/2024-02/NEMETH%202022%20ANNOUNCEMENT%202-6-2024_0.pdf>)
says the PDF and BRF versions "are available without charge". No HTML or
DOCX version is offered. The BRF edition carries a further notice that
restricts reproduction and distribution to accessible formats; it was read
by back-translating contracted braille, so its exact wording is not
confirmed. No site-wide terms page was found on brailleauthority.org
(unverified whether one exists). APH sells print and braille copies
(<https://www.aph.org/product/the-nemeth-braille-code-for-mathematics-and-science-notation-2022-print/>).

The 1972 Revision still matters because most existing software, and rule
numbering such as "Rule XIV §86", refers to it. The current BANA page no
longer lists it.

In the 2022 PDF and in the UEB technical guidelines PDF, the braille
examples are set in a braille font, so text extraction yields Braille ASCII
and not Unicode braille. This makes it practical to read print and braille
example pairs out of the PDF during local test development, subject to the
terms above.

Reading. Verbatim duplication of the 2022 edition is permitted, and
alteration and sale are not. The MIT licence grants the rights to modify and
to sell, so the document, and modified excerpts or tables of its text,
cannot be placed in an MIT repository. The workable course is to cite rule
numbers, link to BANA, and keep downloaded copies out of the repository.
Whether single symbol-to-dots facts and short quoted examples can be reused
is a copyright judgment for the project owner, and BANA can be asked for
permission through the contact printed on its announcement.

Several secondary sources give print and braille example pairs.

| Source | What it is | Location | Terms |
|---|---|---|---|
| APH Nemeth Tutorial | A free web tutorial, lessons 1.1 to 11.15, whose pages hold print mathematics as MathML (the Mathematical Markup Language, described below) and braille as Unicode. | <https://nemeth.aphtech.org/> | No licence on the site. The APH Terms of Use (<https://www.aph.org/terms-of-use/>) say: "you may not use, reproduce, duplicate, distribute, create derivative works based upon … Service Content for any purpose whatsoever without obtaining prior written consent". Whether those terms govern aphtech.org is unverified. |
| APH UEB Math Tutorial | Lessons 1.0 to 10.7 on UEB technical notation. | <https://uebmath.aphtech.org/> | "Copyright © 2025 American Printing House. All Rights Reserved." The page links to the APH Terms of Use. |
| "An Introduction to Braille Mathematics Using UEB with Nemeth: A Course for Transcribers", Second Edition, 2025 | A transcriber course based on the 2022 edition, from the National Library Service for the Blind and Print Disabled (NLS), administered by the National Federation of the Blind (NFB). | Front matter <https://nfb.org/sites/default/files/2025-05/Front%20Matter--Nemeth%20Lesson%20manual%2C%202nd%20edition%202025.pdf>. The NFB landing page returned 403 (unverified). | The front matter has no copyright or licence statement (licensing unverified). It says: "Course materials do not supersede the authority of the official BANA code book." |
| Project INSPIRE | Seven free self-paced courses hosted by Perkins' Paths to Literacy. | <https://www.pathstoliteracy.org/resource/project-inspire/> | <https://www.pathstoliteracy.org/terms-conditions/>: "Title to the content remains with Perkins. Any use of the content not expressly permitted by these T&Cs is a breach of these T&Cs". |
| Nemeth Braille Code Curriculum and Nemeth Symbol Library | A curriculum for pre-kindergarten to grade 2, and a symbol library from kindergarten to calculus with print and braille examples. | <https://www.pathstoliteracy.org/nemeth-curriculum/> and <https://www.pathstoliteracy.org/nemeth-symbol-library/> | The same Perkins terms. The Pearson-hosted copy and Pearson's terms are unverified. |
| Texas School for the Blind and Visually Impaired (TSBVI) | Nemeth reference sheets and online modules. | tsbvi.edu returned 403 on every page tried (unverified). A pointer that resolves: <https://www.pathstoliteracy.org/resource/nemeth-reference-sheets/> | Unverified. |

Reading. None of these is openly licensed. They can be studied and used as a
guide for writing test cases independently. Their example sets cannot be
copied into an MIT repository without permission.

### Unified English Braille

UEB technical notation is defined by the International Council on English
Braille (ICEB) in its Guidelines for Technical Material (GTM), which sit
beside the general UEB rulebook.

| Document | Edition and date | Location | Copyright holder and terms |
|---|---|---|---|
| "Unified English Braille Guidelines for Technical Material" (the title page sets the two halves of the title apart) | "2008 version updated August 2014", 93 PDF pages. Produced by the Maths Focus Group of the ICEB UEB Rules Committee. | Landing page <https://iceb.org/publications/ueb/>, PDF <https://iceb.org/wp-content/uploads/2025/02/guidelines_for_technical_material_2014.pdf>, and BRF <https://iceb.org/wp-content/uploads/2025/02/guidelines_for_technical_material_2014.brf> | ICEB. The PDF has no copyright or licence statement. The landing page says only: "Electronic versions are available for free download in print or braille." Redistribution terms are not stated. |
| GTM section revisions | "1.7. Choice and Placement of Grade 1 Indicators", approved 2025-07-14, and "3. Signs of Operation and Comparison", approved October 2018. The landing page says the GTM is "currently under revision and will be released in sections for immediate use". | <https://iceb.org/wp-content/uploads/2026/02/GTM-1.7-Grade-1-Indicators-Approved.pdf> and <https://iceb.org/wp-content/uploads/2025/02/GTM3_OperationComparison.pdf> | ICEB. Terms are not stated. |
| "The Rules of Unified English Braille, Third Edition 2024" | 408 PDF pages. The Second Edition (2013) is no longer offered on the ICEB page, and its old URL leads to a 404. | <https://iceb.org/wp-content/uploads/2025/10/Rules-of-Unified-English-Braille-2024.pdf> | "Third Edition © 2024, International Council on English Braille." "This publication is licensed under the Creative Commons Attribution-Noncommercial-No Derivative Works 2.5 Australia Licence." (<https://creativecommons.org/licenses/by-nc-nd/2.5/au/>) |
| "Guidance on Transcribing Mathematics and Science in UEB" | BANA, May 2026, 11 pages. It supplements the rulebook and the GTM for the United States and Canada. | Landing page <https://www.brailleauthority.org/unified-english-braille-codebooks> and PDF <https://www.brailleauthority.org/sites/default/files/2026-07/Guidance%20on%20Transcribing%20Math%20and%20Science%20in%20UEB%202026.pdf> | BANA. No terms were seen in the pages read (unverified). |

Reading. The rulebook's licence forbids derivatives and commercial use, so
it cannot be included in an MIT repository. The GTM is free to download, and
nothing more is granted in writing. Both are referred to by section number
and link.

### Presentation MathML

MathML is a specification of the World Wide Web Consortium (W3C), which
holds the copyright in all four documents below.

| Specification | Status and date | Location | Licence named on the document |
|---|---|---|---|
| "Mathematical Markup Language (MathML) Version 3.0 2nd Edition" | W3C Recommendation, 2014-04-10 | <https://www.w3.org/TR/MathML3/> and <https://www.w3.org/TR/2014/REC-MathML3-20140410/> | "W3C liability, trademark and document use rules apply." The link leads to the W3C Document License, <https://www.w3.org/copyright/document-license-2023/>. |
| "MathML Core" | W3C Candidate Recommendation Snapshot, 2025-06-24 (not yet a Recommendation) | <https://www.w3.org/TR/mathml-core/> and <https://www.w3.org/TR/2025/CR-mathml-core-20250624/> | "Copyright © 2025 World Wide Web Consortium. W3C® liability, trademark and permissive document license rules apply." The link leads to the W3C Software and Document License, <https://www.w3.org/copyright/software-license-2023/>. |
| "Mathematical Markup Language (MathML) Version 4.0" | W3C Working Draft, 2026-12-10 (work in progress) | <https://www.w3.org/TR/mathml4/> and <https://www.w3.org/TR/2026/WD-mathml4-20261210/> | The same notice with the years 1998 to 2026, and the same licence. |
| "XML Entity Definitions for Characters (3rd Edition)" | W3C Recommendation, 2023-03-07 | <https://www.w3.org/TR/xml-entity-names/>, with source data at <https://github.com/w3c/xml-entities> and <https://www.w3.org/2003/entities/2007xml/unicode.xml> | The same notice with the years 1998 to 2023, and the same licence. |

The W3C Software and Document License says: "Permission to copy, modify, and
distribute this work, with or without modification, for any purpose and
without fee or royalty is hereby granted", on condition that the full
notice, any existing notices, and a notice of changes are included. The W3C
Document License allows copying with a link, the copyright notice, and the
status, but says: "No right to create modifications or derivatives of W3C
documents is granted pursuant to this license, except as follows". The
exception covers derivative works in software, in material that accompanies
software, and in software documentation. Code examples in a document under
the Document License fall under the Software License.

The master table `unicode.xml`, which maps Unicode characters to entity
names and to LaTeX names, has this header: "Copyright David Carlisle
1999-2025. Use and distribution of this code are permitted under the terms
of the W3C Software Notice and License."
(<https://raw.githubusercontent.com/w3c/xml-entities/gh-pages/unicode.xml>).
The list of named characters in HTML is also at
<https://html.spec.whatwg.org/entities.json>, and its licence was not
checked (unverified).

Reading. Examples and tables from MathML Core, MathML 4, and the entity
definitions can be copied or adapted in an MIT project if the W3C notice and
an attribution line are included. MathML 3 prose is under the stricter
Document License, so equivalent examples are better taken from MathML Core
or MathML 4. Entity tables are best generated from `unicode.xml`, keeping
its copyright header.

### LaTeX mathematics

LaTeX mathematics has no single formal standard. The authoritative layers
are TeX itself (The TeXbook, chapters 16 to 19 and Appendix G), the LaTeX2e
kernel sources, the amsmath package, and the unicode-math symbol table for
Unicode mappings. The rest are reference aids. CTAN is the TeX archive at
ctan.org, and LPPL is the LaTeX Project Public License.

| Reference | Title and version | Location | Copyright holder and licence |
|---|---|---|---|
| LaTeX2e kernel | "The LaTeX2ε Sources" (`source2e.pdf`), dated 2026-11-01, 1,617 pages. The mathematics is in `ltmath.dtx` and `fontdef.dtx`. | <https://ctan.org/pkg/latex-base>, <https://www.latex-project.org/help/documentation/source2e.pdf>, and <https://github.com/latex3/latex2e> | The LaTeX3 Project and others, 1989 to 2026. LPPL 1.3c (<https://www.latex-project.org/lppl/lppl-1-3c/>). |
| Unofficial reference manual | "LaTeX2e: An unofficial reference manual". The site gives June 2026, and the single-page HTML header gives July 2026. It says it is "not official. It has not been reviewed by the LaTeX maintainers." Chapter 16 is "Math formulas". | <https://latexref.xyz/> and <https://latexref.xyz/dev/latex2e.html> | Karl Berry, Stephen Gilmore, and Torsten Martinsen. "Permission is granted to make and distribute verbatim copies of this manual provided the copyright notice and this permission notice are preserved on all copies." Modified versions must carry an identical notice. |
| amsmath | "User's Guide for the amsmath Package (Version 2.1)", revised through 2020-02-18, for amsmath v2.17z (2025-07-09). | <https://ctan.org/pkg/amsmath> and <https://mirrors.ctan.org/macros/latex/required/amsmath/amsldoc.pdf>. The American Mathematical Society's own pages returned 403 (unverified). | American Mathematical Society and the LaTeX3 Project. LPPL 1.3c. |
| The TeXbook | Donald E. Knuth, "The TeXbook" (Addison-Wesley, 1984). | <https://ctan.org/pkg/texbook> | Not free. The source file says: "This manual is copyright (C) 1984 by the American Mathematical Society. All rights are reserved!" CTAN lists it as `other-nonfree`. |
| unicode-math symbol table | "Symbols defined by unicode-math", Will Robertson, v0.8r (2023-08-13), generated from `unicode-math-table.tex`, which has one line per symbol with its code point, macro, and mathematics class. | <https://ctan.org/pkg/unicode-math> and <https://mirrors.ctan.org/macros/unicodetex/latex/unicode-math/unicode-math-table.tex> | Will Robertson and others. LPPL 1.3c per CTAN. The table file has no licence header of its own. |
| Symbol list | "The Comprehensive LaTeX Symbol List", Scott Pakin, v16.0 (2026-04-12), with a plain-text list of commands, `SYMLIST`. | <https://ctan.org/pkg/comprehensive> | Scott Pakin. LPPL 1.3c. |

Reading. LPPL 1.3c is a free licence but is not the MIT licence, and it puts
conditions on distributing modified versions. Reading these sources in order
to write a parser raises no issue. A table derived from
`unicode-math-table.tex` or `SYMLIST` would be an LPPL-derived work, so such
data either stays in a separately licensed file with attribution, or the
mappings are derived from the W3C `unicode.xml` instead. The TeXbook is
cited and never copied.

The related AsciiMath notation is described at <https://asciimath.org/>,
with an informal grammar. The reference implementation is `ASCIIMathML.js`
(<https://github.com/asciimath/asciimathml>), under the MIT licence,
"Copyright (c) 2014 Peter Jipsen and other ASCIIMathML.js contributors".
Version 2.5.2 was read on 2026-12-12, and run to compare its output with this
library's (see `docs/coverage.md`). The names of the symbols in
`asciimath.rs` are those of the language, taken from the site and from
that source. The code and the arrangement of the table are this project's own.

### Braille encodings

**Unicode braille patterns.** The code chart is "Braille Patterns, Range:
2800–28FF", from The Unicode Standard, Version 18.0
(<https://www.unicode.org/charts/PDF/U2800.pdf>). The chart's terms say:
"You may not make copies of or modifications to this publication for public
distribution, or incorporate it in whole or in part into any product or
publication without the express written permission of Unicode." The data
files of the Unicode Character Database, such as
<https://www.unicode.org/Public/UCD/latest/ucd/NamesList.txt>, are under the
Unicode License V3 (<https://www.unicode.org/license.txt>), which grants
permission "to deal in the Data Files or Software without restriction" if
the copyright and permission notice accompanies them. A cell's code point is
U+2800 plus a bit mask in which dot 1 is 0x01, dot 2 is 0x02, dot 3 is 0x04,
dot 4 is 0x08, dot 5 is 0x10, dot 6 is 0x20, dot 7 is 0x40, and dot 8 is
0x80. The 64 six-dot cells are U+2800 to U+283F.

**Braille ASCII.** No Unicode technical note and no current BANA web page
that defines Braille ASCII was found (unverified that none exists). The
sources used are these.

- The liblouis display table `en-us-brf.dis`
  (<https://raw.githubusercontent.com/liblouis/liblouis/master/tables/en-us-brf.dis>)
  is the machine-readable source. Its header calls the encoding "The North
  American Braille ASCII Code", and it lists all 64 cells. The file is under
  the GNU Lesser General Public License (LGPL), version 2.1 or later. Its
  eight-dot companion is `text_nabcc.dis`.
- BANA's "Computer Braille Code, Revised 2000"
  (<https://www.brailleauthority.org/cbc/cbc2000.pdf>) has a table of ASCII
  characters with their dot numbers. Its terms are: "Copyright © 1987, 2000
  by the Braille Authority of North America. This material may be duplicated
  but not altered." A cross-check of 38 entries against the liblouis table
  found no mismatch. It is a transcription code and not the definition of
  Braille ASCII, so it serves as corroboration only.
- <https://en.wikipedia.org/wiki/Braille_ASCII> says the encoding "uses 64
  of the printable ASCII characters to represent all possible dot
  combinations in six-dot braille" (the page's licence was not checked).

The mapping, indexed by the dot bit mask from 0 to 63 (the first character
is a space, the blank cell), is:

```
 A1B'K2L@CIF/MSP"E3H9O6R^DJG>NTQ,*5<-U8V.%[$+X!&;:4\0Z7(_?W]#Y)=
```

BRF files conventionally use capital letters. The common practice of
treating lower-case letters and the characters `` ` { | } ~ `` as the same
cells was not verified. Reading: the mapping is a 64-entry de facto
standard, and writing it out as a constant avoids copying the LGPL table
file.

### Other national codes

Only the location of each code was researched. The licence terms of these
documents were not examined, and no ICEB list of national mathematics codes
was found.

| Code | Authoritative document | Authority | Location and status |
|---|---|---|---|
| French | "Notation mathématique braille", "Première édition janvier 2007", 81 pages | Commission pour l'Évolution du Braille Français (CEBF), printed by the Institut National des Jeunes Aveugles (INJA) and the Association Valentin Haüy (AVH) | Mirror <https://liblouis.io/braille-specs/french/notation_mathematique_braille2_0.pdf> (title page verified). The official AVH or INJA URL is unverified: the former AVH path redirects to the AVH home page, and the INJA site did not connect. |
| Spanish and Ibero-American | "Código matemático unificado para Iberoamérica", "Segunda edición: abril de 2024". The hosting page says it derives from the code approved in Montevideo in 1987. The name CMU, which MathCAT gives to one of its output codes, appears to stand for this code. | Consejo Iberoamericano del Braille (CIB), hosted by the Organización Nacional de Ciegos Españoles (ONCE) | <https://www.once.es/servicios-sociales/braille/consejo-iberoamericano/publicaciones-tecnicas-del-consejo-iberoamericano-del-braille-cib> and PDF <https://www.once.es/servicios-sociales/braille/consejo-iberoamericano/codigo-matematico-unificado-para-iberoamerica/download>. The Comisión Braille Española page returned 401 (unverified). |
| German ("Marburg") | "Das System der Mathematikschrift in der Deutschen Brailleschrift", 2015, in general use since the 2016/17 school year, with a correction notice of July 2021 | Brailleschriftkomitee der deutschsprachigen Länder (BSKDL) | <https://www.bskdl.org/mathematik.html>, and a text version with Unicode braille at <https://www.bskdl.org/download/mathematik/Mathematik%20Braillezeile%20VS%20UBP.txt>. An English translation is hosted by Duxbury at <https://www.duxburysystems.org/codes/guide-beg.htm> (authorship from a snippet, unverified). |
| Cross-national reference | "World Braille Usage, Third Edition", 2013, 226 PDF pages. Each country entry names its mathematics code. | Perkins, ICEB, and NLS. "Copyright © 1954, 1990 by UNESCO. Used by permission 2013." | <https://www.govinfo.gov/content/pkg/GOVPUB-LC19-PURL-gpo38772/pdf/GOVPUB-LC19-PURL-gpo38772.pdf>. The data predates the 2022 Nemeth edition, the 2015 German code, and the 2024 CIB code. |
| Collection | liblouis "braille-specs", a collection of standards documents | liblouis project | <https://liblouis.io/braille-specs/> and <https://github.com/liblouis/braille-specs> |

### Office Math

Office Math (OMML) is specified in section 22.1 of ECMA-376 Part 1, 5th edition, which is
free to download (<https://ecma-international.org/publications-and-standards/standards/ecma-376/>)
and the same as ISO/IEC 29500-1. Some of its printed examples have misprints, such as
`</r>` for `</m:r>` and `&#22EF;`. The tests use them corrected.

Microsoft's Open XML SDK has a validator for the schema of Word's files
(<https://learn.microsoft.com/en-us/office/open-xml/word/how-to-validate-a-word-processing-document>).
`tools/omml-check` uses it. It reads a file and does not show one. Pandoc, whose library
`texmath` (<https://github.com/jgm/texmath>) reads and writes Office Math, could be a
second opinion, run as a separate program. It has not been used.

## MathCAT

MathCAT ("Math Capable Assistive Technology") is a Rust library that
converts MathML to speech, braille, and navigation output. Its repository is
<https://github.com/daisy/MathCAT>, to which the older address
NSoiffer/MathCAT now redirects
(<https://api.github.com/repos/NSoiffer/MathCAT>). Its documentation is at
<https://daisy.github.io/MathCAT/>. The published crate is `mathcat` 0.7.8
(2026-11-16).

**What was inspected.** A local clone was read without building or running
it. Its `HEAD` is the branch `main` at commit `b4f7f96` (committed
2026-12-09), and its manifest gives version 0.7.15-alpha.1. The clone is
shallow, and its remote is the older NSoiffer address. It also holds
single-commit copies of two branches that are not checked out:
`braille-parser` at `04a544c` (committed 2026-12-11 UTC) and `brl2mml` at
`44b5369` (committed 2025-12-16). "Checkout" below means the `main` working
tree unless a branch is named.

**Licence.** MIT. The `LICENSE` file reads "Copyright (c) 2022 NSoiffer",
and the manifest says `license = "MIT"` (checkout). The `braille-parser`
branch has the same file.

**Architecture (checkout).**

- `src/interface.rs` is the public interface. A caller sets the rules
  directory and preferences, passes MathML to `set_mathml`, and then asks
  for speech (`get_spoken_text`), braille (`get_braille`), or navigation.
- `set_mathml` replaces named entities from a table in `src/entities.in`,
  removes namespace prefixes, and parses the text with a fork of the
  `sxd-document` XML parser. Text that is not well-formed XML is an error,
  as is an unknown entity name, and input over 1 MB is refused.
- `src/canonicalize.rs` (about 420 KB) then rewrites the tree. Its module
  comment lists the changes: white space at the ends of tokens is trimmed,
  equivalent characters are mapped to one chosen character, known bad MathML
  is cleaned up, and `mrow` elements are added from operator priorities in
  the MathML operator dictionary. The project documentation adds that a
  number split at a comma is rejoined into one `mn`, and that invisible
  function application, multiplication, addition (for mixed fractions), and
  separators are inserted. Elements without an `id` are given one.
- One rule engine, in `src/speech.rs`, produces both speech and braille.
  Rules are YAML files read at run time. A rule has a `name`, a `tag` (the
  element it applies to), a `match` (an XPath expression), and a `replace`
  list whose items output text (`t:`), evaluate XPath (`x:`), branch
  (`test:`), or bind variables (`with:`).
- `Rules/` holds `Languages/<code>/` for speech, `Intent/`, and
  `Braille/<Code>/` for nine output codes: ASCIIMath, CMU, French, LaTeX,
  Nemeth, Russian, Swedish, UEB, and Vietnam. Each braille directory has a
  rules file, `unicode.yaml`, `unicode-full.yaml`, and `definitions.yaml`.
- Braille is generated in two stages. The rules emit a string in which ASCII
  letters stand for indicators that may or may not be needed (for Nemeth,
  `N` before a digit, `L` before a letter, and `C` for a capital). A cleanup
  function for each code (`nemeth_cleanup` in `src/braille.rs`, built from
  regular expressions) then decides which indicators and spaces remain.
- `build.rs` packs the rules into `rules.zip` for embedding when the
  `include-zip` feature is on. Otherwise the rules directory is found at run
  time.

**Nemeth rules (checkout).** `Rules/Braille/Nemeth/` holds
`Nemeth_Rules.yaml` (43,164 bytes, 1,078 lines, about 50 rules),
`unicode.yaml` (18,501 bytes, about 150 character entries),
`unicode-full.yaml` (74,160 bytes, about 980 entries), and
`definitions.yaml` (429 bytes). The crate survey recorded
`Nemeth_Rules.yaml` as 48.7 KB in the published 0.7.8 crate, so that file
differs between the release and this checkout.

**Nemeth tests (checkout).** `tests/braille/Nemeth/` holds six files with
784 test functions: `AataNemeth.rs` (340), `rules.rs` (273),
`SRE_NemethBase.rs` (79, of which 24 are marked `#[ignore]`),
`SRE_Nemeth72.rs` (48), `chemistry.rs` (31), and `other.rs` (13). They total
about 242 KB. Nearly every case is a MathML string and the expected Unicode
braille, compared by a helper named `test_braille`. A comment at the head of
`rules.rs` says its numbering follows "the Nemeth green book in most cases"
and names the February 2024 posting of the 2022 edition as a newer source.
In all, `tests/braille/` has 2,080 test functions, 290 of them for UEB.

**Position mapping.** The published interface has `get_braille_position` and
`get_navigation_node_from_braille_position`, which map between braille cells
and MathML node ids
(<https://docs.rs/mathcat/latest/libmathcat/interface/index.html>). The
second one regenerates the braille with a candidate node highlighted and
searches for the position; the author reported at most 11 probes of about 1
ms each
(<https://github.com/daisy/MathCAT/issues/125#issuecomment-1951789626>). The
documentation says the offset inside a token is "always '0'"
(<https://daisy.github.io/MathCAT/callers.html>). In the checkout the same
sentence is in `docs/callers.md`, while the code returns the cell distance
from the start of the leaf's braille, under a comment that leaves of several
characters are not handled yet. Two routing defects are on record: a Nemeth
superscript that is not fully highlighted
(<https://github.com/daisy/MathCAT/issues/364>), and grouping indicators
that belong to no node (<https://github.com/daisy/MathCAT/issues/370>).

**Back-translation: public statements.**

- The documentation lists, under future work: "Conversion from braille to
  MathML, with support for partially typed braille. Experimental support for
  UEB and Nemeth has been developed" (<https://daisy.github.io/MathCAT/>,
  status dated 11/14/26). The published crate and its interface page have no
  function that reads braille.
- Issue 318 (<https://github.com/daisy/MathCAT/issues/318>, opened
  2024-11-28, closed 2026-12-03) records the work. The author asked: "what
  should the output be if the braille doesn't make sense? What should it be
  if it is partial input?" On 2026-08-25 the author reported a UEB round trip in
  which "all but 5 tests pass", and a Nemeth round trip of about 293 cases
  with 204 exact matches (69.6%), with the caveat that the Nemeth figure is
  "not trustworthy". An independent test on 2026-11-30 of 251 UEB examples
  from the APH tutorial found that "79% had the same symbols and structure".
  Reported Nemeth misreadings included a lost negation and the element-of
  sign read as a euro sign, which the author traced to signs that share
  cells: "like "="/kappa, they need to check spacing around them."
- An external pull request (<https://github.com/daisy/MathCAT/pull/419>)
  added a parser built on the pest parser generator. It was merged into a
  side branch, `brl2mml`, on 2025-12-16, and the maintainer's review said
  that "the code works on only the most trivial of examples."
- The current work is on the `braille-parser` branch. Its manifest (version
  0.7.9-beta.1) defines opt-in features `from-braille`,
  `from-braille-nemeth`, `from-braille-ueb`, `from-braille-latex`, and
  `from-braille-asciimath`
  (<https://raw.githubusercontent.com/daisy/MathCAT/braille-parser/Cargo.toml>).
  The manifests of `main` and of the `beta-0.7.9` branch have none of them,
  and the published crate's interface has no such function.
- Issues and pull requests filed in December 2026 against that branch show
  the difficulty of partial input. A capital-Greek prefix with no letter
  after it caused a panic (<https://github.com/daisy/MathCAT/issues/1223>),
  and after the fix one of the two typed cells is dropped from the output
  (<https://github.com/daisy/MathCAT/pull/1224>). A bold letter was read
  through a colliding reverse-table entry
  (<https://github.com/daisy/MathCAT/issues/1208>). An extra closing brace
  inside an environment sent the LaTeX reader into an endless loop
  (<https://github.com/daisy/MathCAT/issues/1204>). A later round-trip
  figure is "612 cases and 477 matches" (pull request 1224). Several of
  these items are labelled by their authors as AI-assisted summaries, so
  they are cited as public statements and not as confirmed results.
- On 2026-12-11 the four input parsers on that branch were rewritten as grammars for
  the `peg` crate, a parsing expression grammar
  (<https://github.com/daisy/MathCAT/commit/0d50d94b>). The commit message says that
  the parsers read unfinished or mistaken Nemeth and UEB up to three times (strict,
  unfinished, recovering), that the Nemeth parser went from 2,699 lines to 1,114 and the
  UEB one from 3,335 to 1,222, that the slowest input takes 0.36 ms, and that of 1,284
  tests of reading braille the old parsers fail 246 and the new ones none. It also adds
  tests of every beginning of each input. So the issues above are about code that has
  since been replaced. These are the author's figures. What this project measured on that code is in
  `docs/coverage.md`, under "MathCAT's next version".
- No public statement was found of a mapping from a typed braille cell to a
  MathML node on the editing side (not found).

**Back-translation: what the checkout shows.**

- The `main` working tree has no parser for braille input: no `src/parser/`
  directory, no `from-braille` feature, and no `tests/FromBraille/`
  directory. The traces are a helper named `test_from_braille` in
  `tests/common/mod.rs`, whose body still holds the placeholder comment
  "FIX: call from_braille", a workflow file that names the `braille-parser`
  branch, and the future-work sentence in `docs/index.md`.
- The stored `braille-parser` commit, from before the rewrite described above, does contain
  the parser. It has
  `src/parser/` with one module for each input notation (`nemeth.rs` at
  about 130 KB, `ueb.rs` at about 141 KB, `latex.rs`, and `asciimath.rs`), a
  shared expression tree (`expr.rs`), symbol tables built by reversing the
  forward `unicode.yaml` files, and an architecture note. The entry points
  are `Braille_to_MathML` and `set_mathml_from_braille`. Its tests are in
  `tests/FromBraille/`, with 356 test functions for Nemeth (11 of them in
  `partial.rs`) and 253 for UEB, and a round-trip audit in
  `tests/from_braille_roundtrip.rs`.
- That branch's architecture note says that a parse does not fail because
  the user stopped typing: a missing item becomes U+FFFD in an `mtext`,
  cells that the UEB lexer does not recognize are kept as `mtext`, and an
  unclosed fence gets no invented closer. It also lists Nemeth cells whose
  reading depends on the spaces around them, among them the equals sign and
  kappa.
- The stored `brl2mml` commit (manifest version 0.7.6-beta.1) has
  `src/back_translate/` with pest grammars for Nemeth, UEB, and CMU, which
  matches the pull request above.

**How this project can and cannot use MathCAT.**

- It can be used as a development-only test oracle for Nemeth output. The
  crate survey recommends putting it in a separate comparison-test crate, so
  that its dependency tree never reaches the library.
- It cannot be a dependency of the library. The survey counted about 101
  transitive crates for version 0.7.8 (the checkout's lock file lists 122
  packages, development dependencies included), among them a command-line
  parser, a regular-expression engine, XML and XPath forks, a YAML reader,
  and a zip reader. The source has five `unsafe` sites, which the checkout
  confirms: four calls to `char::from_u32_unchecked` and one to
  `env::set_var`.
- It cannot serve as a reader of unfinished input. `set_mathml` requires
  well-formed XML, and the published interface runs in one direction, from
  MathML to speech and braille.
- Its licence allows its code, rules, and tests to be read as a reference,
  and to be reused if the copyright notice is kept. Its expected outputs are
  a second implementation's reading of the code book, not the code book.
- The repository's `BrailleDocs/` directory holds files named for braille
  specifications, among them the 1972 Nemeth Code and several national
  codes. The manifest excludes that directory from the published crate.

## Desmos's Abraham

Abraham is the braille translation library behind the braille mode of the
Desmos calculators. Everything below comes from public documentation. The
library itself was not read.

| Topic | What is publicly documented | Source |
|---|---|---|
| Purpose | "Abraham is a library for converting between LaTeX and the Braille math codes Nemeth and UEB." | <https://www.desmos.com/api/v1.13/docs/abraham.html> (the same text is in the v1.8 edition) |
| Functions | `latexToNemeth`, `nemethToLatex`, `latexToUeb`, and `uebToLatex`. No MathML function is documented. | Same page |
| Input alphabet | The braille-to-LaTeX functions "expect their input to be six-dot Unicode Braille Characters." Helper functions convert to Braille ASCII and reduce eight-dot cells "by stripping the bottom pair of dots." | Same page |
| Unfinished input | "By default, nemethToLatex and uebToLatex will insert missing delimiters like open or close fraction symbols, and open or close radical symbols." This "allows translating to LaTeX as a user types, even before the expression is complete". | Same page |
| Warnings and strict mode | The result "has a warnings property that lists each location a missing delimiter was inserted." Passing `{strict: true}` turns a missing delimiter into a parse error. | Same page |
| Errors and positions | A result has `isError`, `value`, and, for braille to LaTeX, `warnings`. An error carries one location, as first and last line and column. No cursor mapping and no map between cells and LaTeX positions is documented. | Same page |
| Operator names | "Neither Nemeth nor UEB provide a special convention for operator names", so "Abraham requires a list of expected operators to watch for." A default list is built in, and a caller can pass `operatorNames`. | Same page |
| Scope | The subset of LaTeX that the Desmos calculators support, and braille notations that are easily read and edited on a single-line display. "Abraham does not currently support multi-line notations such as matrices or multi-line addition." | Same page |
| Specification basis | The Nemeth parser and tests are "closely based on" the 1972 Revision, not the 2022 edition. The UEB parser is "derived from rules specified in" the GTM of 2014. | Same page |
| Display setup | Users "should configure their devices to "Computer Braille" mode." | Same page |
| Demonstration | A page that translates between braille and typeset mathematics "as you type", using Abraham and MathQuill. The minified library was not read. | <https://www.desmos.com/braille-demo/index.html> |
| Calculator options | `brailleMode` ("'nemeth', 'ueb', or 'none'"), `sixKeyInput` (the keys S, D, F, J, K, and L), `brailleControls`, and `brailleExpressionDownload`. | <https://www.desmos.com/api/v1.11/docs/index.html> |
| Release history | Version 1.1 added `brailleMode` to the four-function and scientific calculators, and version 1.5 added braille input and output to the graphing calculator. The changelog has no dates (dates unverified). | <https://www.desmos.com/api/changelog> |
| Help Center | "We support the Nemeth and UEB math codes in all of our math tools except the Matrix calculator." (archive 2026-02-17). "As you type, a print version of your equation updates in real-time so that a teacher or sighted partner can follow along." (archive 2023-03-21). | <https://help.desmos.com/hc/en-us/articles/4404860698253> and <https://help.desmos.com/hc/en-us/articles/5685797932813-Accessibility> |
| Implementation, as of 2017 | A patent describes Abraham as "written in a combination of standard JavaScript, a superset known as TypeScript … and JISON", with a "permissive lexer" that "attempts to add opening and closing symbols to otherwise invalid Braille input." It describes the code at filing time. | <https://patents.google.com/patent/US10346135B2/en> |
| Notetakers | HumanWare and APH describe their KeyMath applications as made in partnership with Desmos. Whether those products use Abraham is unverified. | <https://www.humanware.com/wp-content/uploads/2024/10/EN-UG-BNTouch-Update-4.html> and <https://www.aph.org/cultivating-math-skills-on-the-monarch-with-keymath/> |

What is not public:

- **The source code.** The address <https://github.com/desmosinc/abraham>
  returned 404 to unauthenticated requests, the repository is absent from
  the organisation's list of 20 public repositories, the Internet Archive
  has no snapshot of that address, and the npm registry has no such package
  (<https://registry.npmjs.org/@desmos%2fabraham>).
- **The licence.** The documentation states none. Its footer reads "©
  Copyright 2026, Desmos Studio, PBC". It says: "If you are interested in
  using this library, please contact us", and gives a partnerships address.
  No public statement of an open-source licence was found (unverified). The
  Desmos API terms page is rendered by script and could not be read.
- **The current internals.** The only description is the patent text from
  2017, and whether the present code still works that way is unconfirmed.
- **Dates and announcements.** The calendar dates of the braille releases
  are unverified, and no Desmos blog post or conference talk about Abraham
  was found (not found).
- **The current Help Center wording.** The live site returned 403, so the
  two quotations above come from archived copies.

## Other systems and the limits of braille mathematics input

### liblouis and liblouisutdml

- The liblouis README says: "Liblouis also supports math braille (Nemeth and
  Marburg)."
  (<https://raw.githubusercontent.com/liblouis/liblouis/master/README>). The
  Nemeth tables are in liblouisutdml, not in liblouis, and an issue to move
  them back has been open since 2019-08-14
  (<https://github.com/liblouis/liblouis/issues/815>).
- The mathematics pipeline runs forward, from MathML. No documented facility
  of either library turns Nemeth or UEB mathematics back into MathML or
  LaTeX (unverified as a strict negative: it is inferred from the manuals
  and an issue search).
- The liblouisutdml manual says of interlining that back-translation "is
  inadequate for mathematics and depends too much on the quality of the
  liblouis tables."
  (<https://raw.githubusercontent.com/liblouis/liblouisutdml/master/doc/liblouisutdml.texi>).
- The liblouis manual says: "Back-translation is generally harder to do in a
  computer program than forward translation." and "no matter how you bend
  the Braille code, the back-translation process may not be perfect."
  (<https://raw.githubusercontent.com/liblouis/liblouis/master/doc/liblouis.texi>).
- An issue open since 2020-06-07 quotes the statement "Liblouis has no
  support for UEB mathematics"
  (<https://github.com/liblouis/liblouis/issues/967>).
- A numeric defect is open: "In back-translation, a number ends at the first
  character that is not a digit, even when that character was produced by a
  midnum rule." (<https://github.com/liblouis/liblouis/issues/2135>).

### Screen readers

- **JAWS Braille Math Editor.** It was introduced in May 2021 for Nemeth:
  "you can immediately begin typing the equation in Nemeth braille from your
  braille display's keyboard." (a third-party quotation of the vendor text,
  <https://nfbnet.org/pipermail/blindmath_nfbnet.org/2021-May/009838.html>).
  The remaining JAWS statements are verified from archive (2026-10-11) at
  <https://www.freedomscientific.com/training/teachers/accessing-math-content-with-jaws-and-fusion/>.
  The editor now takes Nemeth or UEB, and "a preview pane below the edit
  field visually displays the equation". The result is inserted into the
  document and copied to the clipboard, as MathML by default, or as LaTeX or
  Braille ASCII. It needs a braille display with a keyboard and an English
  braille setting, and editing an existing equation is tied to Word. After
  insertion the braille cursor "always remains at the beginning of the math
  content, even as you move by character".
- UEB input reached JAWS around late 2024 through MathCAT (a conference
  abstract, verified from archive 2026-07-12,
  <https://accessinghigherground.org/digital-ueb-math-braille-math-editor-in-word-with-jaws-ueb-input-output-with-mathcat/>).
  The exact build is unverified. A Norwegian user reported that no
  mathematics code can be set with a Norwegian braille table
  (<https://github.com/daisy/MathCAT/issues/1059#issuecomment-7041604962>).
- Not documented anywhere that could be read: which component parses the
  typed braille, what the editor does with invalid or half-typed braille,
  and any cell-level cursor link between the edit field and the preview
  (unverified).
- **NVDA.** "NVDA uses MathCAT for reading mathematical content." No braille
  mathematics input is documented. NVDA's braille input is literary and
  works one word at a time: "translation can only reflect the braille word
  you are typing and cannot consider existing text."
  (<https://raw.githubusercontent.com/nvaccess/nvda/master/user_docs/en/userGuide.md>).
- **Access8Math**, an NVDA add-on under the GNU General Public License (GPL)
  version 2.0, lists "Convert LaTeX/Nemeth to MathML."
  (<https://raw.githubusercontent.com/tsengwoody/Access8Math/master/readme.md>).
  Its Nemeth reader is a grammar of 62 lines for the Lark parser library
  that produces LaTeX. No error recovery or handling of partial input was
  seen in the three files read (unverified as behaviour), and UEB input is
  not listed
  (<https://github.com/tsengwoody/Access8Math/tree/master/addon/globalPlugins/Access8Math/lib/nemeth>).

### Notetakers

- **HumanWare KeyMath** (BrailleNote Touch Plus guide,
  <https://www.humanware.com/wp-content/uploads/2024/10/EN-UG-BNTouch-Update-4.html>):
  "While typing in KeyMath, no speech or visual math is immediately
  available." The print rendering appears after Enter. The codes are Nemeth,
  UEB, French mathematics, untranslated braille, and LaTeX in computer
  braille. The guide also says: "you must write your function while
  respecting the syntax of your selected Braille code … for it to be parsed
  properly."
- **KeySoft version 6** moved mathematics entry into the word processor
  (<https://www.humanware.com/news/braillenote-touch-plus-update-v-6/>).
  Whether the print rendering updates on each keystroke is unverified.
- **APH Monarch.** The word processor translates Nemeth or UEB mathematics
  to MathML for the teacher
  (<https://www.aph.org/making-math-more-accessible-monarchs-word-processor/>).
  Its KeyMath gives two-letter feedback: "ge" when an equation can be
  graphed and "er" when it cannot
  (<https://www.aph.org/cultivating-math-skills-on-the-monarch-with-keymath/>).
- **HIMS** devices have a mathematics mode with UEB and Nemeth, according to
  a reseller's knowledge base
  (<https://sastltd.zohodesk.eu/portal/en/kb/articles/polaris-maths>). The
  official manual was not located (unverified). No documentation of
  mathematics entry on Orbit Research devices was found (not found).

### Transcription software

- **Duxbury DBT** has a batch path from Nemeth within UEB to print. The
  documented failure on an unfinished construct is that an export option is
  disabled: "The problem might be caused by an error in the text such as
  starting a square root and not ending it."
  (<https://duxburysystems.com/documentation/dbt12.5/mathematics/math_brl_UEB_nemeth_print.htm>).
  Duxbury also says: "DBT does not offer an extensive array of tools to help
  you with direct math entry." (<https://duxburysystems.com/dbt_math.asp>).
  No equivalent page for UEB technical notation was found (not found).
- **BrailleBlaster** takes mathematics as ASCIIMath, not braille:
  "BrailleBlaster uses ASCII Math to create mathematical equations." Its
  six-key entry is not translated
  (<https://brailleblaster.org/docs/manual/manualV2_1.php>). It uses MathCAT
  to generate Nemeth and UEB from MathML
  (<https://daisy.github.io/MathCAT/>).

### Pearson's Accessible Equation Editor

The live site reset every connection, so these statements are verified from
archive (2025-02-15 for the FAQ page and 2025-05-20 for the others) at
<https://accessibility.pearson.com/resources/aee/about>, `/faq`, and
`/instructions`.

- The editor "accepts Nemeth braille input, which it translates into printed
  math notation that it displays for a sighted user." Its own rule-based
  translator works from Content MathML, which is its internal format.
- It is limited to one line, to Nemeth ("we are not certain if similar
  support for UEB math is possible"), and to no LaTeX in either direction.
- It is a structure editor, not a parser of typed text. A full cell
  (dots 123456) marks a place that waits for input, typing an opening parenthesis
  also inserts the closing one, and a finished expression is marked with dot
  8 under each cell.
- Live entry forced two departures from standard Nemeth. "Dot 5 is required
  to terminate an exponent." Because the equals sign and the lower-case
  Greek kappa are the same cells, "it is necessary to enter Dots 46 two
  times followed by Dots 13 in order to produce Kappa."
- On navigation the FAQ says: "Arrowing through a math expression is another
  area where we have some substantial work to do."
- No repository or licence was found, so it is treated as proprietary
  (unverified). The same developer's later Equalize Editor is described as
  "Compiled JavaScript, not open source"
  (<https://docs.google.com/presentation/d/1SUlnvRPu-V3cpsYkhp7jDZ325LGhp6Gb/htmlpresent>).

### Microsoft Office and other tools

- Microsoft's RichEdit component accepts Nemeth input, per a 2017 post by M.
  Sargent: "the equations build up on screen as soon as the math braille
  input becomes unambiguous." At that time "the math braille facility isn't
  hooked up to Narrator or other screen readers."
  (<https://learn.microsoft.com/en-us/archive/blogs/murrays/setting-and-getting-math-speech-braille-unicodemath-latex>).
  Its present status is unverified.
- A companion post gives the most explicit public design for an insertion
  point on a braille line: dots 7 and 8 mark the insertion point, and dot 8
  can be turned on for the cells of the innermost argument that contains it,
  which settles whether a position is at the start of a base or of its
  superscript
  (<https://learn.microsoft.com/en-us/archive/blogs/murrays/math-braille-ui>).
- BackNem is a back-translator from Nemeth to MathML built on the ANTLR 4
  parser generator, with 7 commits, a last push on 2018-06-03, and no
  licence detected (<https://github.com/SusanJ/Baknem>). brl2mml converts
  between braille and MathML for UK mathematics braille only, under GPL
  version 2 (<https://sourceforge.net/projects/brl2mml/>).
- A GitHub organisation at the University of Washington publishes
  `braille-bridge`, described as a "Braille to LaTeX/Markdown converter"
  with Nemeth support. Only the descriptions were read, and the licences are
  unverified (<https://github.com/brailletools>).
- Snippet only: latex2nemeth on CTAN (GPL version 3, LaTeX to Nemeth only),
  the MAVIS work of 1998 on Nemeth to LaTeX, and the reverse direction of
  the Universal Maths Conversion Library.

### Academic work

- **Winsight** (Gopal, Wang, Gupta, Chitnis, Guo, and Karshmer, HCII 2007,
  LNCS 4556, pages 309 to 318,
  <https://rd.springer.com/content/pdf/10.1007/978-3-540-73283-9_35.pdf>)
  explains why parsing Nemeth is hard. "The Nemeth code notation falls in
  the class of languages known as context sensitive languages", and "it is
  not an LALR(1) language." Of script levels it says that a context-free
  grammar that counts the level indicators "cannot be written". On failure,
  an expression "is output unchanged", and the paper says that "automatic
  error detection and correction during parsing is extremely difficult." It
  also shows that separating text from mathematics is ambiguous. Winsight is
  a batch tool that turns scanned paper braille into LaTeX.
- **S. Jolly, "Nemeth braille math and LaTeX source as braille"**, TUGboat
  40(1), 2019 (<https://tug.org/TUGboat/tb40-1/tb124jolly-braille.pdf>): "An
  urgent need for future work is accurate and free automated backtranslation
  from braille math to print math." Her BackNem parsers "can recognize input
  errors" and "continue processing despite encountering input errors."
- **W3C www-math list, July 2021.** N. Soiffer: "back translation of Nemeth
  requires a back tracking parser because context is needed in some cases to
  understand what the braille cell(s) represent."
  (<https://lists.w3.org/Archives/Public/www-math/2021Jul/0034.html>). S.
  Dooley: "Examples exist where the same printed notation results in
  different Braille encodings"
  (<https://lists.w3.org/Archives/Public/www-math/2021Jul/0031.html>). M.
  Sargent describes deciding where an integrand ends as "admittedly a
  heuristic"
  (<https://lists.w3.org/Archives/Public/www-math/2021Jul/0014.html>).
- **A 2023 CSUN conference session** (Perkins and NWEA): "A major barrier is
  the lack of an adequate, two-way method for getting math equations to and
  from a refreshable braille display."
  (<https://www.csun.edu/cod/conference/sessions/2023/index.php/public/presentations/view/1283.html>).

### Summary of documented behaviour

| Question | What is documented |
|---|---|
| Ambiguity when reading Nemeth | The code is context-sensitive and not LALR(1) (Winsight), and reading it "requires a back tracking parser" (W3C list). The equals sign and kappa share cells, which Pearson handles by doubling a cell and MathCAT by spacing. Operator names need a word list (Abraham). Finding the end of an integrand is a heuristic (Microsoft). Separating text from mathematics is a heuristic (Winsight). |
| Unfinished input while typing | Abraham inserts missing delimiters and reports warnings, and its strict mode makes them parse errors. Pearson avoids the question by inserting closers and placeholders itself. Microsoft builds the equation once the input "becomes unambiguous". MathCAT's experimental parser keeps cells it cannot read as `mtext`. KeyMath shows nothing until Enter. The JAWS editor has a live preview, and its behaviour on partial input is undocumented. |
| Failure on bad input | Winsight outputs the expression unchanged. DBT disables an export option. Monarch KeyMath shows "er". The Desmos calculator shows an error on Tab. |
| Cursor routing between braille and print | MathCAT maps a braille position to a node on the reading side. The JAWS viewer moves focus with routing keys, and the JAWS editor leaves the cursor at the start of the mathematics. Microsoft published a design that uses dots 7 and 8. Pearson reports "some advances supporting cursor tracking". Abraham documents none. |
| UEB technical input | Documented for Desmos, JAWS through MathCAT (English only), HumanWare, APH, and HIMS (each per the vendor), and MathCAT (experimental). Not offered by Pearson or Equalize, not listed by Access8Math, not documented for DBT braille to print, and absent from liblouis. |

## Rust libraries

The survey judged each crate against these constraints for the library: no
`unsafe` code, a build for Windows, macOS, Linux, Android, iOS, and
WebAssembly without a JavaScript runtime, a C toolchain, or network access,
few dependencies, and licences compatible with MIT (no GPL or LGPL linkage).
Licence identifiers are given as the registry reports them. AGPL is the GNU
Affero General Public License, and MPL is the Mozilla Public License.

Versions, release dates, and licences come from the crates.io registry and
are verified. The other figures are weaker. A count of `unsafe` is a keyword
scan of the published source that does not cover dependencies. A dependency
count is an approximate resolution over all targets with default features.
No crate was build-tested for WebAssembly. GitHub archive status and
last-push dates could not be retrieved for five repositories
(katex-rs/katex-rs, erweixin/RaTeX, matheusmota-dev-br/mathra,
xu-cheng/katex-rs, and whentze/liblouis-rust) and are unverified.

The verdict column says what the project did: used, used in development only
(a development dependency does not reach users of the library), or not used.
The survey recommended no runtime dependency for the library in any area,
and the library has none. Two crates are used in development: `proptest`,
for the property tests, and `mathcat`, in the separate comparison tool.
Where the survey named a crate as a candidate and the project has not taken
it up, the row says so.

### Lossless syntax trees

| Crate | Version (date) | Licence | Verdict and reason |
|---|---|---|---|
| `rowan` | 0.17.0 (2026-08-02) | MIT OR Apache-2.0 | Not used. Its nodes are untyped, and its internals use `unsafe` (37 hits). It is the reference design for lossless trees. |
| `cstree` | 0.14.0 (2026-04-22) | MIT OR Apache-2.0 | Not used. It is a fork of rowan with 17 dependencies, `unsafe` internals, and no mutation interface. |
| `syntree` | 0.20.3 (2026-11-29) | MIT OR Apache-2.0 | Not used. It is the nearest fit (no dependencies, and two `unsafe fn` declarations), but the survey preferred a hand-written tree. |
| `tree-sitter` | 0.27.2 (2026-11-07) | MIT | Not used. It needs a C toolchain, and its grammars are generated C. |
| `ungrammar` | 1.16.1 (2022-03-05) | MIT OR Apache-2.0 | Not used. It is an aid to code generation and helps only if a generation step is added. |
| `eventree` | 0.7.0 (2023-11-01) | MIT OR Apache-2.0 | Not used. It has been inactive since 2023, and its internals use `unsafe`. |

### Lexing and parsing

| Crate | Version (date) | Licence | Verdict and reason |
|---|---|---|---|
| `logos` | 0.16.2 (2026-12-06) | MIT OR Apache-2.0 | Not used. TeX and Nemeth lexing depends on context, which suits a hand-written scanner better than a generated one. |
| `chumsky` | 0.14.2 (2026-11-17) | MIT | Not used. It has the fullest set of recovery strategies in the survey, but its internals use `unsafe` (131 hits), it is not designed around lossless trees, and a default feature pulls in a C build dependency. |
| `winnow` | 1.0.5 (2026-11-05) | MIT | Not used. It has no dependencies, but recovery exists only behind a feature named `unstable-recover`. |
| `nom` | 8.0.0 (2025-01-26) | MIT | Not used. It has no recovery facility, and its maintenance is slow. |
| `pest` | 2.9.7 (2026-11-24) | MIT OR Apache-2.0 | Not used. The first failure ends the parse with one error, and a default feature pulls in a C build dependency on common targets. |
| `lalrpop`, `lalrpop-util` | 0.23.2 (2026-10-19) | Apache-2.0 OR MIT | Not used. It needs a build script and an unambiguous LR(1) grammar, and it has no mode for partial input. |
| `peg` | 0.8.6 (2026-05-04) | MIT | Not used. No recovery interface was found (unverified beyond its README and test list). |
| `combine` | 4.6.10 (2026-12-08) | MIT | Not used. No advantage was found, and its claim of partial-input support is unverified. |
| `ariadne`, `codespan-reporting`, `miette` | 0.6.0, 0.13.1, 7.6.0 | MIT, Apache-2.0, Apache-2.0 | Not used in the library. They render diagnostics, which concerns only a command-line tool. |

### XML for MathML

| Crate | Version (date) | Licence | Verdict and reason |
|---|---|---|---|
| `quick-xml` | 0.42.0 (2026-08-22) | MIT | Not used. It is the one crate the survey would accept if a dependency were wanted: it forbids `unsafe`, has one dependency, reports byte positions, can be configured to tolerate unmatched tags, and has an HTML5 entity table behind a feature. The tree and the recovery would still be written by hand. |
| `roxmltree` | 0.21.3 (2026-12-11) | MIT OR Apache-2.0 | Not used. The first error aborts the parse, so it cannot read partial input. |
| `xmlparser` | 0.13.6 (2023-09-30) | MIT/Apache-2.0 | Not used. It is a tokenizer with a span on every token, but it has had no release since 2023. |
| `xml` (formerly `xml-rs`) | 1.4.0 (2026-08-06) | MIT | Not used. It is strict, and it reports row and column but no byte offsets. |
| `xot` | 0.31.2 (2025-04-09) | MIT | Not used. It is strict and has 36 dependencies. |
| `html5ever`, `xml5ever` | 0.40.1, 0.40.0 (2026-09-14) | MIT OR Apache-2.0 | Not used. They are tolerant, but they report line numbers only, follow HTML semantics, and have 28 dependencies. |
| `html5gum` | 0.9.2 (2026-11-18) | MIT | Not used. It was the second candidate: a tolerant tokenizer with byte spans and the HTML entity table, but its HTML tokenization rules differ from XML. |
| `xmloxide` | 0.6.0 (2026-11-20) | MIT | Not used. It was first released on 2026-02-28 and has 261 `unsafe` hits. |
| `uast-xml` | 0.1.4 (2026-12-04) | MIT | Not used. It was eleven days old at the survey date. |
| `htmlize`, `entities` | 1.1.0, 1.0.1 | MIT OR Apache-2.0, MIT | Not used. They are entity tables as data, and a table generated at development time avoids the dependency. |

### LaTeX parsers and converters

| Crate | Version (date) | Licence | Verdict and reason |
|---|---|---|---|
| `pulldown-latex` | 0.8.0 (2026-07-28) | MIT | Not used. Its events carry no source spans, and its repository was archived on 2026-11-30. |
| `latex2mathml` | 0.2.3 (2020-04-27) | MIT | Not used. It has been unmaintained since 2020, has no spans, and fails on incomplete input. |
| `mitex` | 0.2.4 (2024-06-17) | Apache-2.0 | Not used. It is a converter from LaTeX to Typst with 68 dependencies. Its tolerant tree makes it a design reference. |
| `katex` (bindings) | 0.4.6 (2023-02-05) | MIT OR Apache-2.0 | Not used. It needs a JavaScript engine. |
| `katex-rs` | 0.4.0 (2026-12-01) | MIT | Not used. The survey named it as a possible development-only cross-check of LaTeX to MathML. It is strict, built for rendering, and has 35 dependencies. |
| `ratex-parser` | 0.1.16 (2026-11-16) | MIT | Not used. It is strict and has 32 dependencies. |
| texlab parser | Workspace 5.26.0, not on crates.io | GPL-3.0 | Not used. It is excluded by licence. Its ideas may be studied, and its code is not copied. |
| `tex-parser` | 0.1.0 (2021-03-24) | LGPL-2.1-or-later | Not used. It is excluded by licence. |
| `unlatex` | 0.1.0 (2023-02-02) | MIT OR Apache-2.0 | Not used. It runs a JavaScript library in an embedded engine written in C. |
| `math-core` | 0.9.1 (2026-12-09) | MIT | Not used. The survey named it as a possible development-only cross-check of LaTeX to MathML Core. It works in one direction, is strict, and has 23 dependencies. |
| `typst-syntax` | 0.15.1 (2026-07-17) | Apache-2.0 | Not used. It parses Typst mathematics, not LaTeX. |
| `rust-latex-parser` | 0.2.0 (2026-10-31) | MIT | Not used. It is the closest in aim (a span on every node, no failure on half-typed input, and no dependencies), but it is not lossless, and it also accepts plain notation that is not LaTeX. |
| `techy` | 0.2.0 (2026-11-18) | MIT OR Apache-2.0 | Not used. It is a general parser for LaTeX-like macros with spans and a tolerant mode. It does not know mathematical structure, and it was first released on 2026-09-21. |
| `badness-parser` | 0.15.0 (2026-12-03) | MIT | Not used. It builds a document-level tree for a formatter and has 25 dependencies. |
| `uast-math` | 0.1.4 (2026-12-04) | MIT | Not used. It has the same idea as this project without braille, but it was eleven days old at the survey date, with 63 dependencies and a C build dependency. |
| `texform` | 0.12.0 (2026-11-29) | Apache-2.0 | Not used. It was not examined in depth. |
| `tex2math`, `katex-parser`, `tex2typst-rs` | 2.5.0, 0.1.1, 0.4.1 | LGPL-3.0-only, AGPL-3.0, GPL-3.0-or-later | Not used. They are excluded by licence. |

### MathML models

| Crate | Version (date) | Licence | Verdict and reason |
|---|---|---|---|
| `mathml` | 0.4.4 (2020-04-18) | MIT OR Apache-2.0 | Not used. It covers Content MathML only and is unmaintained. |
| `mathml-rs` | 0.1.2 (2021-08-19) | MIT OR Apache-2.0 | Not used. It covers Content MathML only and is unmaintained. |
| `mathml-core` | 0.1.7 (2024-01-11) | MPL-2.0 | Not used. Its licence is a weak copyleft, it writes output only, and it is inactive. |
| `alemat` | 0.8.0 (2023-12-26) | Apache-2.0 | Not used. It is a builder and renderer with no parser, and it has been inactive since 2023. |
| `math-core-renderer-internal` | 0.9.1 (2026-12-09) | MIT | Not used. It is an internal crate with no stable interface and no parser. |
| `mt-mathml` | 1.4.0 (2026-12-09) | MIT OR Apache-2.0 | Not used. It is the closest typed reader and writer of Presentation MathML, but it is strict, and it was first released on 2026-10-12. |
| `formel` | 0.4.1 (2026-12-03) | MIT | Not used. It is a layout engine. |

### Braille

No crate was found that back-translates Nemeth to MathML or LaTeX.

| Crate or project | Version (date) | Licence | Verdict and reason |
|---|---|---|---|
| liblouis (C library) | Active | LGPL-2.1 or later (tools: GPL-3 or later) | Not used. It is excluded by licence, and it is written in C. |
| `louis`, `louis-sys` | 0.6.2, 0.6.1 (2018-10-17) | GPL-3.0 | Not used. They are excluded by licence and have been unmaintained since 2018. |
| `liblouis`, `liblouis-sys` | 0.4.1 (2025-09-26) | LGPL-2.1-or-later | Not used. They are excluded by licence, and they link a system library. |
| `louis-rs` | 0.4.3 (2026-12-11) | LGPL-2.1-or-later | Not used. It is excluded by licence. It is a pure Rust reimplementation by the liblouis organisation, in beta. |
| `braille` | 1.0.3 (2021-07-25) | MIT | Not used. It generates Unicode braille and box-drawing characters and does no translation. |
| `braille-ascii` | 0.1.0 (2022-12-11) | MIT OR Apache-2.0 | Not used. A 64-entry table is simple to write by hand. |
| `mathcat` | 0.7.8 (2026-11-16) | MIT | Used in development only, in `tools/mathcat-diff`, as an oracle for braille output. See [MathCAT](#mathcat). |
| `mathra` | 1.12.0 (2026-11-10) | (MIT OR Apache-2.0) AND OFL-1.1 | Not used. The survey named it as a possible second oracle for Nemeth output. It works in one direction and was first released on 2026-10-20, and its README says its braille "still needs a braille transcriber's review before it reaches students". |
| `momors-braille`, `braillify` | 0.14.5, 2.3.0 | BSD-3-Clause, Apache-2.0 | Not used. They have no mathematics. |

### Text positions

| Crate | Version (date) | Licence | Verdict and reason |
|---|---|---|---|
| `text-size` | 1.1.1 (2023-06-30) | MIT OR Apache-2.0 | Not used. It is an acceptable dependency (two small types, no dependencies, and no `unsafe`), but the survey preferred about 150 lines of hand-written offset code. |
| `line-index` | 0.1.2 (2024-10-18) | MIT OR Apache-2.0 | Not used. It is built around lines and columns, and it has `unsafe` code. |
| `str_indices` | 0.4.4 (2024-10-31) | MIT OR Apache-2.0 | Not used. It has the right functions, but its `unsafe` code buys nothing on short formulas. |
| `ropey` | 1.6.1 (2023-10-18) | MIT | Not used. It is more than single formulas need. |
| `unicode-segmentation` | 1.14.0 (2026-12-08) | MIT OR Apache-2.0 | Not used. It is needed only if a caret must move by grapheme cluster. |
| `unicode-width` | 0.2.3 (2026-10-28) | MIT OR Apache-2.0 | Not used in the library. It concerns column alignment in a command-line tool. |
| `lsp-positions` | 0.3.4 (2024-12-13) | MIT OR Apache-2.0 | Not used. Its upstream repository is archived. |

### Testing

| Crate | Version (date) | Licence | Verdict and reason |
|---|---|---|---|
| `proptest` | 1.12.0 (2026-10-10) | MIT OR Apache-2.0 | Used in development only. It runs the property tests for round trips and for the absence of panics. |
| `quickcheck` | 1.1.0 (2026-02-10) | Unlicense OR MIT | Not used. It is an alternative to proptest that the survey did not select. |
| `expect-test`, `insta` | 1.5.1 (2024-12-21), 1.49.0 (2026-10-03) | MIT OR Apache-2.0, Apache-2.0 | Not used. The survey suggested one or the other for expected-output tests; the expected outputs are plain tables in the test files instead. |
| `libfuzzer-sys`, `arbitrary`, `cargo-fuzz` | 0.4.13, 1.5.0, 0.13.2 | (MIT OR Apache-2.0) AND NCSA, MIT OR Apache-2.0, MIT OR Apache-2.0 | Used for the targets in `fuzz/`, a crate of its own, because libFuzzer needs a C++ toolchain and a nightly compiler. `arbitrary` comes with `libfuzzer-sys` and is not used directly. |
| `bolero` | 0.13.7 (2026-10-03) | MIT | Not used. It is one harness for several fuzzers, it has 41 dependencies, and the survey did not select it. |
| `datatest-stable`, `libtest-mimic` | 0.3.3, 0.8.2 | MIT OR Apache-2.0, MIT/Apache-2.0 | Not used. A plain loop over corpus files does the same work without their dependencies. |
| `similar-asserts`, `pretty_assertions` | 2.0.0, 1.4.1 | Apache-2.0, MIT OR Apache-2.0 | Not used. They are assertions that show differences, and the survey did not select them. |
| `afl`, `honggfuzz` | 0.19.2, 0.5.63 | Apache-2.0, MIT/Apache-2.0/Unlicense/WTFPL | Not used. They are external fuzzers with C toolchains. |
| `criterion`, `divan` | 0.8.2, 0.1.21 | Apache-2.0 OR MIT, MIT OR Apache-2.0 | Not used. They are benchmark harnesses, and the survey did not select them. |

### Command line

| Crate | Version (date) | Licence | Verdict and reason |
|---|---|---|---|
| `clap` | 4.6.10 (2026-11-24) | MIT OR Apache-2.0 | Not used. It is more than a small translator needs. |
| `lexopt` | 0.3.2 (2026-02-28) | MIT | Not used. It was the survey's choice if arguments were not parsed by hand, with no dependencies and no `unsafe`; the command-line tool parses its few arguments by hand. |
| `pico-args` | 0.5.0 (2022-06-04) | MIT | Not used. It is adequate, but it has had no release since 2022. |
| `bpaf` | 0.9.29 (2026-11-12) | MIT OR Apache-2.0 | Not used. It is a combinator-style parser of about 9,000 lines, and the survey did not select it. |
| `argh`, `gumdrop` | 0.1.19, 0.8.1 | BSD-3-Clause, MIT/Apache-2.0 | Not used. They are derive macros with no advantage here. |
| `rustyline` | 19.0.0 (2026-10-17) | MIT | Not used. The survey allowed it as an optional feature of the command-line crate only. It has `unsafe` code and platform dependencies, and it does not build for WebAssembly; the interactive demonstration reads plain lines from standard input. |
| `reedline` | 0.53.0 (2026-11-09) | MIT | Not used. It has 58 dependencies. |
| `crossterm`, `termion` | 0.29.0, 4.0.6 | MIT, MIT | Not used. They are needed only to build a custom line editor, and termion has no Windows support. |
| `linefeed`, `noline` | 0.6.0, 0.5.1 | MIT/Apache-2.0, MPL-2.0 | Not used. The first is unmaintained, and the second is meant for embedded targets. |

Several crates that overlap this project's scope were first released in
2026: `rust-latex-parser`, `techy`, `badness-parser`, `mt-mathml`, `mathra`,
`uast-math`, `katex-rs`, `ratex-parser`, and `xmloxide`. None has a track
record yet, and the survey advises looking at them again in six months.

## Licensing summary

| External work | Licence or terms | What that permits this repository to do |
|---|---|---|
| Nemeth Code 2022 (BANA) | All rights reserved: "may be duplicated, but not altered or sold" | Reading it, citing its rules by number and title, and linking to it are permitted. Vendoring it, or including modified excerpts or tables of its text, is not. |
| Nemeth 2022 errata, 1972 Revision, 2007 to 2015 updates, 2018 guidance, and chemistry notation (BANA and APH) | No terms are stated (unverified), so all rights are assumed to be reserved. | They can be read, cited, and linked. |
| BANA "Computer Braille Code, Revised 2000" | "may be duplicated but not altered" | It can be cited as corroboration of the Braille ASCII mapping. |
| APH tutorials, the NLS and NFB course, Project INSPIRE, the Nemeth curriculum and symbol library, and TSBVI material | None is openly licensed. The APH and Perkins terms restrict reuse, and the rest are unstated or unverified. | They can be studied, and test cases can be written independently. Their example sets cannot be copied. |
| UEB Guidelines for Technical Material and its section revisions (ICEB) | Free to download, with no licence stated | They can be read, cited by section number, and linked. On quoting examples, see [The UEB examples in the tests](#the-ueb-examples-in-the-tests). |
| The Rules of Unified English Braille 2024 (ICEB) | Creative Commons Attribution-Noncommercial-No Derivative Works 2.5 Australia | It can be read, cited, and linked. Neither it nor anything derived from it can be included. |
| BANA guidance on mathematics and science in UEB, 2026 | Not stated (unverified) | It can be read, cited, and linked. |
| MathML 3 (W3C) | W3C Document License | It can be quoted in software documentation with the W3C notice. Its marked code examples fall under the Software License. |
| MathML Core, MathML 4, and XML Entity Definitions (W3C) | W3C Software and Document License | Examples and tables can be copied or adapted, with the W3C notice and an attribution line. |
| `unicode.xml` | W3C Software Notice and License | Entity and character tables can be generated from it, if its copyright header is kept. |
| LaTeX2e sources, amsmath, unicode-math, and the Comprehensive LaTeX Symbol List | LPPL 1.3c | They can be read in order to write a parser. Data derived from them is an LPPL-derived work and would need a separately licensed file with attribution. |
| LaTeX2e unofficial reference manual | Its own permission notice (verbatim copies, and modified versions under an identical notice) | It can be read and cited. |
| The TeXbook | All rights reserved | It can be cited only. |
| ECMA-376 (Ecma International) | Free to download. Its terms were not examined. | It can be read and cited. Short fragments of XML from its examples are in the tests. |
| Open XML SDK (Microsoft) | MIT | It is used by a development tool, and is no part of the library. |
| AsciiMath (`ASCIIMathML.js`) | MIT | It can be read, cited, and run for comparison, which is all that was done. Reuse would need the copyright notice. |
| Unicode code charts | Unicode terms of use, which forbid redistribution and incorporation | They can be cited only. |
| Unicode Character Database files | Unicode License V3 | The data can be used, with the copyright and permission notice. |
| National codes (CEBF, CIB, and BSKDL documents) and World Braille Usage | Not examined, apart from the UNESCO copyright line of World Braille Usage | They can be cited and linked only. |
| liblouis and its tables | LGPL-2.1 or later (tools: GPL-3 or later) | It can be consulted as a reference, and its tools can be run as a separate process in a test harness, which is not linkage. It cannot be linked, and its rules and table text cannot be copied into MIT source. |
| liblouisutdml | LGPL-3 or later (tools: GPL-3 or later) | The same applies as for liblouis. |
| MathCAT | MIT | It can be used as a development-only oracle and read as a reference. Reuse of its code, rules, or tests would need its copyright notice. |
| `mathra`, `math-core`, and `katex-rs` | (MIT OR Apache-2.0) AND OFL-1.1, MIT, and MIT | They could be used as development-only cross-checks. None is used. |
| Other permissively licensed crates | MIT, Apache-2.0, BSD, Unlicense, or a dual of these | They could be depended on. A crate under Apache-2.0 alone adds notice and patent-clause obligations for downstream users. |
| Copyleft crates (`louis`, `liblouis`, `louis-rs`, texlab, `tex-parser`, `tex2math`, `katex-parser`, `tex2typst-rs`, and `mathml-core`) | GPL, LGPL, AGPL, or MPL | They cannot be depended on, and nothing can be copied from them. |
| Desmos Abraham | No public licence (unverified). It is offered by arrangement with Desmos. | Its public documentation can be read. No code is available to use. |
| Access8Math, brl2mml, and latex2nemeth | GPL-2.0, GPL version 2, and GPL version 3 (the last from a snippet only) | Their documentation can be read. Their code cannot be copied or linked. |
| Pearson Accessible Equation Editor, Equalize Editor, JAWS, KeyMath, Duxbury DBT, and BackNem | Proprietary, or no licence found | Only their public documentation can be read. |
| Papers, list posts, and vendor documentation quoted above | The copyright of their authors and publishers | They can be quoted briefly with attribution, and linked. |

Reading. Rust links statically by default, and static linking is the only
option on iOS and WebAssembly. Section 6 of the LGPL version 2.1 then
requires that recipients be able to relink against a modified library, which
an MIT library cannot promise on behalf of its users. The survey excluded
the LGPL braille libraries for this reason, and noted that one of them could
later sit behind a separate, separately licensed adapter crate. A
development dependency does not reach downstream users, so the licence and
`unsafe` concerns of the test tools affect only this project's own test
builds.

### What this repository does not contain

- No copy of any specification: no PDF or BRF file of the Nemeth Code, the
  UEB documents, or a national code, and no copy of a W3C, LaTeX, or Unicode
  document. They are cited by title, by rule or section number, and by URL.
- No rule text from a braille specification. Rules are referred to by number
  and title.
- No example collection copied from the tutorials, courses, and symbol
  libraries listed above.
- No code, rule file, or table file from another translator. That covers
  liblouis, liblouisutdml, and louis-rs (LGPL), Access8Math, brl2mml, and
  texlab (GPL), and MathCAT (MIT), and it covers Abraham and the Pearson and
  Equalize editors, whose code is not public.
- No dependency of the library or of the command-line tool on code under the
  GPL, LGPL, AGPL, or MPL, and no linkage to such code.

Two things that the repository does contain are stated here, so that the
list is not read more broadly than it is meant.

- The test suite holds individual examples from the UEB documents, described
  under [The UEB examples in the tests](#the-ueb-examples-in-the-tests), and
  from the 2022 Nemeth Code, each
  cited by its example number, with the print transcribed by hand into LaTeX
  and the braille written in Braille ASCII
  (`crates/math-bridge/tests/support/code_book.rs` and
  `crates/math-bridge/tests/nemeth_spec.rs`). The decision to include them,
  and its reasons, are under [What the project
  decided](#what-the-project-decided).
- The comparison tool in `tools/mathcat-diff` is a separate workspace that
  names the `mathcat` crate as a dependency, and two unit tests compare a
  few signs and three short expressions with the braille in named MathCAT
  tests. No MathCAT source, rule, or test file is in the source tree.

## What the project decided

This section records what was done with the research above. The reasoning
behind the design itself is in `docs/architecture.md`.

### Nothing is reused in the library

The library has no dependencies and contains no code, rule, or table taken
from another project. The reasons are in the sections above: the existing
translators run in one direction or are not available, the permissively
licensed parsing crates either stop at the first error or bring `unsafe`
code and dependencies that the library's constraints exclude, and the parts
that could have been reused (a 64-entry braille table, offset conversion, a
tolerant XML tokenizer) are each smaller than the dependency that would
replace them. The Braille ASCII table in `braille.rs` was written out from
the 64-character sequence given above, not copied from the liblouis file.
The MathML entity names in `mathml.rs` are a short list for the characters
in the subset, checked against the HTML named-character list.

### MathCAT is a test oracle and nothing more

MathCAT is the only other implementation used, and only by
`tools/mathcat-diff`, which is a workspace of its own so that MathCAT's
dependencies never enter the library's build. The comparison and its result
are described in `docs/coverage.md`. Where the two programs differ, the code
book decides; agreement between them is treated as corroboration and not as
proof, because both could share a misreading. The experimental
back-translation on MathCAT's `braille-parser` branch was read about, as
recorded above, and run on this project's examples to compare the results
(`docs/coverage.md`). None of it was copied.

### Abraham was read about, not read

Only Desmos's public documentation was consulted. The source is not public,
its licence is unknown, and nothing here is derived from it. Its documented
behaviour on unfinished input (inserting the missing delimiters and listing
them as warnings) is the nearest prior art for this project's central
requirement, and the two differ in one respect that matters: this library
keeps the unfinished state in its tree and reports it, and does not insert
what was not typed unless an option asks for closed output.

### The code-book examples in the tests

The requirement that every implemented braille rule be tested against the
authoritative specification cannot be met without the specification's
examples. The tests therefore hold more than 500 examples from the 2022 Nemeth Code:
for each, its example number, the print transcribed by hand into LaTeX, and
the braille cells exactly as the book gives them, without the opening and
closing Nemeth Code indicators that surround every example.

BANA's notice on the book is "This material may be duplicated, but not
altered or sold." The project's reading is that quoting individual examples,
unaltered and with their source, for the purpose of checking software
against the code, is within that notice and within ordinary fair quotation.
The project also treats them as BANA's material and not its own:

- The examples are **not covered by this repository's MIT licence**. The
  files that hold them say so, and so does the README.
- No rule text or prose from the book is in the repository. Rules are cited
  by number, and the symbol tables in the code state which cells stand for
  which signs in the code's own form.
- The examples are 410 of the roughly 1,200 in the book. Some of them
  (3-48, 3-102, 4-64, 6-9, 8-50, 8-63, 9-7, 10-57, 14-68, 21-18, 21-38, 24-11, 25-72,
  26-7, 26-10, 26-12, and 26-23) are quoted in part: the mathematics without the
  words or punctuation around it, or a line or two of a list of exercises. They
  are marked so in the table.

This is a judgement, not legal advice, and the project owner can revisit it.
If BANA objects, the examples can be removed and the tests reduced to
citations, at the cost of the traceability they provide. BANA's announcement
of the 2022 edition gives a contact for questions about the code.

### The UEB examples in the tests

The same need applies to UEB. `crates/math-bridge/tests/support/ueb_book.rs`
holds 176 rows: 153 from the *Guidelines for Technical Material* and its
revised sections, 11 from *The Rules of Unified English Braille*, and 12 from
BANA's guidance. Each has its section or example number, the print
transcribed by hand into LaTeX, and the braille exactly as the document gives
it. Where an example is a sentence or a chain of several expressions, the row
may hold one of them.

The terms are less clear than for the Nemeth Code. The *Guidelines* and BANA's
guidance state none. The *Rules* are under a licence that forbids commercial
use and derivative works. The project's reading is that single short
expressions, quoted unaltered and with their source in order to check software
against the rules, are ordinary quotation, and not a copy or a derivative of
the documents. They are treated as ICEB's and BANA's material: the file and the
README say that they are not covered by the MIT licence, and no rule text is in
the repository.

This is a judgement too, and not legal advice. If ICEB or BANA objects, the
file can be removed without touching the library.

### Errata

The October 2025 errata are applied. They delete Rule 24.1.e and the two
examples under it, on the grounds that the fraction line is no longer
treated as a sign of operation and that the dot 5 between signs of operation
applies only to plus and minus signs (Rule 20.6). The library follows Rule
20.6, and the two deleted examples are not in the tests.

### Braille ASCII spellings

Braille ASCII has two characters for some cells. The research above could
not find a formal statement of that. The evidence the project relies on is
the code book itself: its electronic text writes the same indicator
sometimes with one character and sometimes with the other (the superscript
indicator appears as `^` and as `~`, dot 4 as `@` and as a grave accent, and
the termination indicator as `]` and as `}`), and lower-case letters stand
for the same cells as capitals throughout. The library accepts both
spellings on input and writes one of them.

### Open questions

- No certified transcriber has reviewed the output (see
  `docs/limitations.md`).
- The licence terms of the errata and of the documents for other national
  codes were not examined, and would need to be before those codes are
  implemented.
- Whether to ask BANA and ICEB for explicit permission for the test examples
  is undecided.
