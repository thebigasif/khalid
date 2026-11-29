# Hidden characters are removed at every door text comes in by

Number: next free.

**Status:** Proposed, 2026-11-29. Founder request: remove the hidden marks AI writing tools leave, by default.

## Context

Text from AI writing tools, and text copied from web pages, often carries characters a reader cannot see: zero-width spaces, soft hyphens, text direction marks, tag characters, variation selectors and narrow or other unusual spaces. People do not type them. They split words for site search, change what a copied phrase contains, and can be read out by screen readers. The founder asked that Khalid remove them by default, so a published post carries the text a person would type.

Text reaches Khalid by many paths. The editor, the Admin API and the MCP server all save through the post and entry stores. Every import writes through one plan. `khalid build`, `khalid serve`, its live re-renders, the Content API's bodies and the search index each read the files. A writer may also edit a file by hand.

## Decision

- **One cleaner, in `khalid-content`** (`remove_hidden_characters`, `find_hidden_characters`). It reads a whole file as front matter plus markdown and leaves code alone: fenced and indented code blocks and inline code. It keeps what a language needs: the zero-width joiner inside an emoji sequence, the joiners between letters of Arabic, the Indic scripts and their neighbours (and a joiner after a virama), one variation selector after an emoji or a Han character, and the tags of a subdivision flag.
- **Writes are cleaned.** The post store and the entry store clean the whole file before every save, and `khalid import` cleans every planned markdown file. The file on disk is then clean, which keeps the source of truth and the published page the same.
- **Reads for publishing are cleaned.** The content tree that `khalid build` and `khalid serve` read is cleaned in memory (`ContentTree::without_hidden_characters`), and so are the Content API's bodies, the content index and the search pages. A file edited by hand is therefore published clean without Khalid writing into `content/` (BL-FS-2).
- **`khalid lint` reads the files as they are,** so its new `hidden-characters` rule can say where a file still holds them, and `khalid lint --fix` cleans the whole file. The rule is a tip (`info`): it never costs score points, since the published page is clean either way by default.
- **One setting, on by default:** `remove_hidden_characters` in `site.toml`. It is read at start, like the other settings the stores are wired with, so changing it needs a restart.

## Consequences

- A no-break space typed on purpose becomes a normal space. Writers who need one write `&nbsp;`, which Khalid leaves alone.
- Joiners between letters of two different scripts, or between Latin letters, are removed even where a typographer placed one by hand.
- A site that wants the characters kept sets `remove_hidden_characters = false`; the lint tip still shows, and can be turned off in `lint.toml`.
