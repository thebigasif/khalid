//! Hidden characters: the invisible and look-alike characters that AI
//! writing tools and copied text leave behind, and that people do not type.
//!
//! Khalid removes them by default, so a published post carries the text the
//! way a person types it (`remove_hidden_characters` in `site.toml`). Each
//! one is either dropped, such as a zero-width space, or turned into a
//! normal space, such as a narrow no-break space. Characters a language
//! needs stay: the joiner inside an emoji sequence, the joiners of Arabic,
//! Persian and the Indic scripts, the variation selector that asks for an
//! emoji picture, and the tags of a flag such as Scotland's. Text inside
//! fenced, indented and inline code never changes.

use std::borrow::Cow;
use std::ops::Range;

use crate::front_matter::split;

/// What kind of text is scanned, which decides what counts as code.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum TextShape {
    /// A whole content file: front matter, then a markdown body.
    File,
    /// A markdown body, whose code stays as written.
    Markdown,
    /// Plain text with no code, such as a title.
    Plain,
}

/// One hidden character found in a text, where a writer can find it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HiddenCharacter {
    line: usize,
    column: usize,
    character: char,
}

impl HiddenCharacter {
    /// The line it is on, counting from 1.
    pub fn line(&self) -> usize {
        self.line
    }

    /// The character's place in its line, counting characters from 1.
    pub fn column(&self) -> usize {
        self.column
    }

    /// The character itself.
    pub fn character(&self) -> char {
        self.character
    }

    /// Its code point as Unicode writes it, such as `U+200B`.
    pub fn code_point(&self) -> String {
        format!("U+{:04X}", u32::from(self.character))
    }

    /// Its name in plain words, such as "zero-width space".
    pub fn name(&self) -> &'static str {
        name_of(self.character)
    }
}

/// What happens to one hidden character.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Change {
    /// It goes.
    Drop,
    /// It becomes a normal space.
    Space,
}

/// One hidden character at its byte offset in the scanned text.
#[derive(Debug, Clone, Copy)]
struct Hit {
    at: usize,
    character: char,
    change: Change,
}

/// `text` without its hidden characters, borrowed when it has none.
pub fn remove_hidden_characters(text: &str, shape: TextShape) -> Cow<'_, str> {
    let hits = scan(text, shape);
    if hits.is_empty() {
        return Cow::Borrowed(text);
    }
    let mut clean = String::with_capacity(text.len());
    let mut from = 0;
    for hit in &hits {
        clean.push_str(text.get(from..hit.at).unwrap_or_default());
        if hit.change == Change::Space {
            clean.push(' ');
        }
        from = hit.at.saturating_add(hit.character.len_utf8());
    }
    clean.push_str(text.get(from..).unwrap_or_default());
    Cow::Owned(clean)
}

/// Every hidden character in `text`, in order, with its line and column.
pub fn find_hidden_characters(text: &str, shape: TextShape) -> Vec<HiddenCharacter> {
    let hits = scan(text, shape);
    let mut found = Vec::with_capacity(hits.len());
    let (mut line, mut column, mut from) = (1, 1, 0);
    for hit in hits {
        for c in text.get(from..hit.at).unwrap_or_default().chars() {
            if c == '\n' {
                line += 1;
                column = 1;
            } else {
                column += 1;
            }
        }
        found.push(HiddenCharacter {
            line,
            column,
            character: hit.character,
        });
        from = hit.at;
    }
    found
}

/// The hidden characters of `text`, by byte offset, in order.
fn scan(text: &str, shape: TextShape) -> Vec<Hit> {
    if !text.chars().any(is_candidate) {
        return Vec::new();
    }
    match shape {
        TextShape::Plain => scan_region(text, 0, &[]),
        TextShape::Markdown => scan_region(text, 0, &code_ranges(text)),
        TextShape::File => scan_file(text),
    }
}

/// The hidden characters of a whole file: a byte-order mark at its start,
/// then the front matter as plain text and the body as markdown.
fn scan_file(text: &str) -> Vec<Hit> {
    let mut hits = Vec::new();
    let (start, rest) = match text.strip_prefix('\u{feff}') {
        Some(rest) => {
            hits.push(Hit {
                at: 0,
                character: '\u{feff}',
                change: Change::Drop,
            });
            (text.len().saturating_sub(rest.len()), rest)
        }
        None => (0, text),
    };
    match split(rest) {
        Ok(parts) => {
            let body_at = text.len().saturating_sub(parts.body.len());
            let header = text.get(start..body_at).unwrap_or_default();
            hits.extend(scan_region(header, start, &[]));
            let code = code_ranges(parts.body);
            hits.extend(scan_region(parts.body, body_at, &code));
        }
        Err(_) => hits.extend(scan_region(rest, start, &code_ranges(rest))),
    }
    hits
}

/// The hidden characters of `region`, which starts at byte `base` of the
/// scanned text, outside the byte ranges of `region` in `code`.
fn scan_region(region: &str, base: usize, code: &[Range<usize>]) -> Vec<Hit> {
    let chars: Vec<char> = region.chars().collect();
    let mut hits = Vec::new();
    let mut code = code.iter().peekable();
    for (index, (at, character)) in region.char_indices().enumerate() {
        while code.next_if(|range| range.end <= at).is_some() {}
        if code.peek().is_some_and(|range| range.contains(&at)) {
            continue;
        }
        if let Some(change) = change_of(&chars, index) {
            hits.push(Hit {
                at: base.saturating_add(at),
                character,
                change,
            });
        }
    }
    hits
}

/// What happens to the character at `index` of `chars`, read with the
/// characters around it, or `None` when it stays.
fn change_of(chars: &[char], index: usize) -> Option<Change> {
    let c = *chars.get(index)?;
    let prev = index.checked_sub(1).and_then(|i| chars.get(i)).copied();
    let next = chars.get(index.saturating_add(1)).copied();
    let kept = match c {
        '\u{00A0}' | '\u{1680}' | '\u{2000}'..='\u{200A}' | '\u{202F}' | '\u{205F}' => {
            return Some(Change::Space);
        }
        '\u{200D}' => {
            let emoji = prev.is_some_and(ends_emoji) && next.is_some_and(is_pictographic);
            emoji || joins_script(prev, next)
        }
        '\u{200C}' => joins_script(prev, next),
        '\u{FE0E}' | '\u{FE0F}' => {
            prev.is_some_and(is_pictographic)
                || (prev.is_some_and(|p| p.is_ascii_digit() || p == '#' || p == '*')
                    && next == Some('\u{20E3}'))
        }
        '\u{FE00}'..='\u{FE0D}' | '\u{E0100}'..='\u{E01EF}' => prev.is_some_and(is_han),
        '\u{E0000}'..='\u{E007F}' => in_flag(chars, index),
        _ if is_dropped(c) => false,
        _ => return None,
    };
    (!kept).then_some(Change::Drop)
}

/// Whether `c` may be a hidden character, before its neighbours are read.
fn is_candidate(c: char) -> bool {
    matches!(
        c,
        '\u{00A0}'
            | '\u{1680}'
            | '\u{2000}'..='\u{200D}'
            | '\u{202F}'
            | '\u{205F}'
            | '\u{FE00}'..='\u{FE0F}'
            | '\u{E0000}'..='\u{E007F}'
            | '\u{E0100}'..='\u{E01EF}'
    ) || is_dropped(c)
}

/// Whether `c` always goes, whatever is around it.
fn is_dropped(c: char) -> bool {
    matches!(
        c,
        '\u{00AD}'
            | '\u{061C}'
            | '\u{180E}'
            | '\u{200B}'
            | '\u{200E}'
            | '\u{200F}'
            | '\u{202A}'..='\u{202E}'
            | '\u{2060}'..='\u{2064}'
            | '\u{2066}'..='\u{2069}'
            | '\u{FEFF}'
            | '\u{FFF9}'..='\u{FFFB}'
    )
}

/// Whether the tag character at `index` belongs to a flag such as
/// Scotland's: a black flag, tag letters, then the cancel tag.
fn in_flag(chars: &[char], index: usize) -> bool {
    let is_letter = |c: &char| ('\u{E0020}'..='\u{E007E}').contains(c);
    let before = chars.get(..index).unwrap_or_default();
    let letters_before = before.iter().rev().take_while(|c| is_letter(c)).count();
    let base = index
        .checked_sub(letters_before.saturating_add(1))
        .and_then(|i| chars.get(i));
    if base != Some(&'\u{1F3F4}') {
        return false;
    }
    match chars.get(index) {
        Some('\u{E007F}') => letters_before > 0,
        Some(c) if is_letter(c) => {
            let after = chars.get(index.saturating_add(1)..).unwrap_or_default();
            let letters_after = after.iter().take_while(|c| is_letter(c)).count();
            after.get(letters_after) == Some(&'\u{E007F}')
        }
        _ => false,
    }
}

/// Whether a joiner between `prev` and `next` joins letters of a script
/// that needs it, such as Arabic, Persian or Hindi. After a virama, the
/// sign that drops a consonant's vowel, it may end a word, as in the
/// older spelling of Malayalam's word-final letters.
fn joins_script(prev: Option<char>, next: Option<char>) -> bool {
    let after_script = prev.is_some_and(is_joining_script);
    after_script && (next.is_some_and(is_joining_script) || prev.is_some_and(is_virama))
}

/// Whether `c` is the virama of an Indic or Southeast Asian script.
fn is_virama(c: char) -> bool {
    matches!(
        c,
        '\u{094D}'
            | '\u{09CD}'
            | '\u{0A4D}'
            | '\u{0ACD}'
            | '\u{0B4D}'
            | '\u{0BCD}'
            | '\u{0C4D}'
            | '\u{0CCD}'
            | '\u{0D4D}'
            | '\u{0DCA}'
            | '\u{1039}'
            | '\u{103A}'
            | '\u{17D2}'
    )
}

/// Whether `c` belongs to a script whose writers type the zero-width
/// joiner and non-joiner: Arabic and its neighbours, the Indic scripts,
/// and the scripts of South and Southeast Asia and Mongolia.
fn is_joining_script(c: char) -> bool {
    matches!(
        c,
        '\u{0600}'..='\u{06FF}'
            | '\u{0700}'..='\u{07FF}'
            | '\u{0860}'..='\u{08FF}'
            | '\u{0900}'..='\u{0DFF}'
            | '\u{0F00}'..='\u{0FFF}'
            | '\u{1000}'..='\u{109F}'
            | '\u{1780}'..='\u{18AF}'
            | '\u{1B00}'..='\u{1B7F}'
            | '\u{A8E0}'..='\u{A8FF}'
            | '\u{A980}'..='\u{A9FF}'
            | '\u{AA60}'..='\u{AAFF}'
            | '\u{ABC0}'..='\u{ABFF}'
            | '\u{FB50}'..='\u{FDFF}'
            | '\u{FE70}'..='\u{FEFC}'
            | '\u{10D00}'..='\u{10D3F}'
            | '\u{11000}'..='\u{11DFF}'
    )
}

/// Whether `c` can end the part of an emoji before a joiner: a picture, a
/// skin tone, or the selector that asks for the picture.
fn ends_emoji(c: char) -> bool {
    is_pictographic(c) || c == '\u{FE0F}'
}

/// Whether `c` is a character that can show as an emoji picture.
fn is_pictographic(c: char) -> bool {
    matches!(
        c,
        '\u{00A9}'
            | '\u{00AE}'
            | '\u{203C}'
            | '\u{2049}'
            | '\u{2122}'
            | '\u{2139}'
            | '\u{2194}'..='\u{21AA}'
            | '\u{231A}'..='\u{23FF}'
            | '\u{24C2}'
            | '\u{25AA}'..='\u{25FE}'
            | '\u{2600}'..='\u{27BF}'
            | '\u{2934}'..='\u{2935}'
            | '\u{2B05}'..='\u{2B55}'
            | '\u{3030}'
            | '\u{303D}'
            | '\u{3297}'
            | '\u{3299}'
            | '\u{1F000}'..='\u{1FAFF}'
    )
}

/// Whether `c` is a Chinese, Japanese or Korean ideograph, which a
/// variation selector may follow to pick its exact form, as in names.
fn is_han(c: char) -> bool {
    matches!(
        c,
        '\u{3400}'..='\u{4DBF}' | '\u{4E00}'..='\u{9FFF}' | '\u{F900}'..='\u{FAFF}' | '\u{20000}'..='\u{3FFFF}'
    )
}

/// The plain name of a hidden character.
fn name_of(c: char) -> &'static str {
    match c {
        '\u{00A0}' => "no-break space",
        '\u{202F}' => "narrow no-break space",
        '\u{1680}' | '\u{2000}'..='\u{200A}' | '\u{205F}' => "unusual space",
        '\u{200B}' => "zero-width space",
        '\u{200C}' => "zero-width non-joiner",
        '\u{200D}' => "zero-width joiner",
        '\u{FEFF}' => "byte-order mark",
        '\u{00AD}' => "soft hyphen",
        '\u{2060}' => "word joiner",
        '\u{2061}'..='\u{2064}' => "invisible maths sign",
        '\u{180E}' => "Mongolian vowel separator",
        '\u{061C}'
        | '\u{200E}'
        | '\u{200F}'
        | '\u{202A}'..='\u{202E}'
        | '\u{2066}'..='\u{2069}' => "text direction mark",
        '\u{FE00}'..='\u{FE0F}' | '\u{E0100}'..='\u{E01EF}' => "variation selector",
        '\u{E0000}'..='\u{E007F}' => "tag character",
        '\u{FFF9}'..='\u{FFFB}' => "annotation mark",
        _ => "hidden character",
    }
}

/// The byte ranges of `body` that are code: fenced blocks with their
/// fences, indented blocks, and inline code with its backticks. An
/// unclosed fence runs to the end, as markdown reads it.
fn code_ranges(body: &str) -> Vec<Range<usize>> {
    let mut code = Vec::new();
    let mut fence: Option<(char, usize, usize)> = None;
    let mut paragraph: Option<usize> = None;
    let (mut after_blank, mut in_indented) = (true, false);
    let mut at: usize = 0;
    for line in body.split_inclusive('\n') {
        let start = at;
        at = at.saturating_add(line.len());
        let content = line.trim_end_matches(['\n', '\r']);
        if let Some((mark, length, opened)) = fence {
            if closes(content, mark, length) {
                code.push(opened..at);
                fence = None;
            }
            continue;
        }
        if let Some((mark, length)) = opens(content) {
            flush(body, paragraph.take(), start, &mut code);
            fence = Some((mark, length, start));
            (after_blank, in_indented) = (false, false);
            continue;
        }
        let blank = content.trim().is_empty();
        let indented = content.starts_with("    ") || content.starts_with('\t');
        if !blank && indented && paragraph.is_none() && (after_blank || in_indented) {
            code.push(start..at);
            (after_blank, in_indented) = (false, true);
            continue;
        }
        in_indented &= blank;
        if blank {
            flush(body, paragraph.take(), start, &mut code);
            after_blank = true;
            continue;
        }
        paragraph.get_or_insert(start);
        after_blank = false;
    }
    if let Some((_, _, opened)) = fence {
        code.push(opened..body.len());
    }
    flush(body, paragraph, body.len(), &mut code);
    code.sort_by_key(|range| range.start);
    code
}

/// The fence mark and its length when `line` opens a fenced code block.
fn opens(line: &str) -> Option<(char, usize)> {
    let trimmed = line.trim_start();
    let mark = trimmed.chars().next().filter(|c| *c == '`' || *c == '~')?;
    let length = trimmed.chars().take_while(|c| *c == mark).count();
    (length >= 3).then_some((mark, length))
}

/// Whether `line` closes a block opened by `length` of `mark`.
fn closes(line: &str, mark: char, length: usize) -> bool {
    let trimmed = line.trim_start();
    let run = trimmed.chars().take_while(|c| *c == mark).count();
    run >= length && trimmed.chars().skip(run).all(char::is_whitespace)
}

/// Adds the inline code of the paragraph that runs from `start` to `end`
/// of `body`, when there is one open.
fn flush(body: &str, start: Option<usize>, end: usize, code: &mut Vec<Range<usize>>) {
    let Some(start) = start else {
        return;
    };
    let text = body.get(start..end).unwrap_or_default();
    code.extend(
        inline_code(text)
            .into_iter()
            .map(|range| range.start.saturating_add(start)..range.end.saturating_add(start)),
    );
}

/// The byte ranges of `text` inside backticks: a run of backticks opens
/// a code span that a run of the same length closes. A run with no match
/// is plain text, and a backslash escapes a backtick outside code.
fn inline_code(text: &str) -> Vec<Range<usize>> {
    let bytes = text.as_bytes();
    let run_at = |from: usize| {
        bytes
            .get(from..)
            .unwrap_or_default()
            .iter()
            .take_while(|b| **b == b'`')
            .count()
    };
    let mut spans = Vec::new();
    let mut index = 0;
    while let Some(&byte) = bytes.get(index) {
        if byte == b'\\' {
            index = index.saturating_add(2);
            continue;
        }
        if byte != b'`' {
            index = index.saturating_add(1);
            continue;
        }
        let open = run_at(index);
        let inside = index.saturating_add(open);
        let mut look = inside;
        let mut close = None;
        while let Some(&next) = bytes.get(look) {
            if next == b'`' {
                let run = run_at(look);
                if run == open {
                    close = Some(look.saturating_add(run));
                    break;
                }
                look = look.saturating_add(run);
            } else {
                look = look.saturating_add(1);
            }
        }
        match close {
            Some(end) => {
                spans.push(index..end);
                index = end;
            }
            None => index = inside,
        }
    }
    spans
}
