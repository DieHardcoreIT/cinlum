# Cinlum typography

macOS, iOS, iPadOS and tvOS use Apple's native system face. Linux and
Windows embed Inter through GPUI. Android reads these same resources
through Compose. No system font installation is required.

The four static fonts are instances of [Inter from Google Fonts](https://github.com/google/fonts/tree/main/ofl/inter)
at optical size 14, with weights 400, 500, 600 and 700. They were generated
with fontTools 4.69.1 using `instantiateVariableFont` and
`updateFontNames=True`. The [SIL Open Font License](licenses/Inter-OFL.txt)
ships with every build that embeds these files.

| Role | Desktop and mobile | TV | Weight |
| --- | ---: | ---: | --- |
| Page title | 24 | 44 | Bold |
| Section | 18 | 36 | Bold |
| Poster title | 13 | 26 | Semibold |
| Metadata | 11.5 | 22 | Regular |

Sizes are logical units before user scaling. Use a 28-unit page inset on
desktop and wide layouts, and 20 on phones. TV retains its own safe area.
