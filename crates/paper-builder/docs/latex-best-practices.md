# Paper Builder LaTeX Notes

- Keep figures as EPS for IEEE-compatible source packaging.
- Keep generated tables in `tables/*.tex` and include them from sections.
- Keep citations in `references.bib`; do not inline raw web text.
- The arXiv package contains LaTeX sources, bibliography, figures, tables, and `latexmkrc`.
- Common repairs: escape TeX metacharacters, remove missing `\input` references, and rebuild after BibTeX warnings.
