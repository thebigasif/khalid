---
title: "Hidden characters"
order: 67
---

# Hidden characters

AI writing tools and copied text often leave characters in a post that you cannot see. Examples are zero-width spaces, soft hyphens and marks that set the direction of text. People do not type them, and they can break search on your site, copying and pasting, and screen readers. Khalid removes them by default, so every post carries clean text, the way a person types it.

## What Khalid removes

| Character | What happens |
| --- | --- |
| Zero-width space (U+200B) | Removed |
| Zero-width joiner (U+200D) and non-joiner (U+200C) | Removed, except where a language or an emoji needs them |
| Byte-order mark (U+FEFF), anywhere in the file | Removed |
| Soft hyphen (U+00AD) | Removed |
| Word joiner (U+2060) and invisible maths signs (U+2061 to U+2064) | Removed |
| Text direction marks (U+200E, U+200F, U+061C, U+202A to U+202E, U+2066 to U+2069) | Removed |
| Tag characters (U+E0000 to U+E007F) | Removed, except inside a flag such as Scotland's |
| Variation selectors (U+FE00 to U+FE0F, U+E0100 to U+E01EF) | Removed, except one right after an emoji, or after a Chinese, Japanese or Korean character |
| Mongolian vowel separator (U+180E) and annotation marks (U+FFF9 to U+FFFB) | Removed |
| No-break space (U+00A0), narrow no-break space (U+202F) and other unusual spaces (U+1680, U+2000 to U+200A, U+205F) | Turned into a normal space |

To keep a space that never breaks, write `&nbsp;` in the markdown. Khalid leaves it as you wrote it.

## What Khalid keeps

- **Emoji.** The joiner inside an emoji made of several pictures, such as a family or a rainbow flag, stays. So does the selector that asks for the colour picture of a symbol, and the tags of the flags of England, Scotland and Wales.
- **Languages that need joining characters.** Arabic, Persian, Urdu, Hindi and the other Indic scripts, and the scripts of Southeast Asia and Mongolia, use the zero-width joiner and non-joiner inside words. Between two letters of those scripts they stay.
- **Code.** Text inside fenced code blocks, indented code blocks and inline code never changes, since a code sample may show these characters on purpose.

## Where it happens

Khalid cleans text at every door it comes in by:

- when you save a post, a page or another entry in the editor, through the Admin API or through the MCP server, so the file on disk is clean;
- when `khalid import` brings posts in from WordPress, Ghost, Medium, Substack or a markdown folder;
- when `khalid build` and `khalid serve` read your files, so a file you edited by hand is published clean too. The Content API and site search read the same clean text.

A file you edit by hand keeps its hidden characters on disk until you save it in the admin or run `khalid lint --fix`.

## Find and remove them in your files

`khalid lint` gives a `hidden-characters` tip for each post whose file still holds hidden characters. It names the first three and where they are, such as `zero-width space (U+200B) on line 12, column 5` or `in the title`. A tip never costs points in the post's score.

```bash
khalid lint --fix
```

`--fix` removes them from every post file the tip names, code aside, and says how many went. To stop the tip, turn the rule off in `lint.toml`:

```toml
[rules]
hidden-characters = "off"
```

## Turn it off

To keep hidden characters in what Khalid saves and publishes, set this in `site.toml`, then restart `khalid serve`:

```toml
remove_hidden_characters = false
```

`khalid lint` still shows the tip, since the files hold the characters.
