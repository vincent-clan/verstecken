# Embedded fonts

All fonts here are subsets of open-source families licensed under the **SIL Open Font
License 1.1**. The full license texts are stored alongside the binaries as
`OFL-Fraunces.txt`, `OFL-Manrope.txt`, and `OFL-NotoSansSC.txt`. These subset files are
modified versions used only for rendering the Verstecken Studio interface and are not
sold on their own.

| File | Family / source | Build |
| --- | --- | --- |
| `Fraunces-Display.ttf` | [Fraunces](https://github.com/undercasetype/Fraunces), Google Fonts | Variable instance `opsz=110, wght=600, SOFT=40, WONK=1`, subset to Latin + punctuation |
| `Manrope-Regular.ttf` | [Manrope](https://github.com/sharanda/manrope), Google Fonts | Variable instance `wght=400`, subset to Latin + punctuation |
| `Manrope-SemiBold.ttf` | Manrope | `wght=600` |
| `Manrope-Bold.ttf` | Manrope | `wght=700` (reserved for future UI emphasis) |
| `NotoSansSC-Regular.ttf` | [Noto Sans SC](https://fonts.google.com/noto/specimen/Noto+Sans+SC), Google Fonts | Static 400 (from Google Fonts), subset to ASCII, punctuation, fullwidth forms, and GB2312 CJK characters |
| `NotoSansSC-Bold.ttf` | Noto Sans SC | Static 700, same subset |

The Noto license carries the reserved name *"Source"*; these subsets are named Noto Sans SC
and do not use that reserved name. Subset builds were produced with `fonttools`
(`fontTools.varLib.instancer` + `fontTools.subset`).

Sources (Google Fonts repository, `ofl/` directory):

- <https://github.com/google/fonts/tree/main/ofl/fraunces>
- <https://github.com/google/fonts/tree/main/ofl/manrope>
- <https://github.com/google/fonts/tree/main/ofl/notosanssc>
