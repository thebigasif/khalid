//! The hidden characters `remove_hidden_characters` in `site.toml` takes
//! out of a site's text, on by default: zero-width spaces, soft hyphens,
//! text direction marks and the other characters AI writing tools leave
//! that people do not type (`khalid_content::remove_hidden_characters`).
//!
//! Every door text comes in by uses this module: the content read for
//! `khalid build` and `khalid serve`, the Content API's bodies and the
//! search index, the files the Admin API, the editor and the MCP server
//! save, and the files `khalid import` writes.

use std::borrow::Cow;
use std::path::Path;

use khalid_content::{
    ContentError, ContentTree, HiddenCharacter, PostFront, TextShape, find_hidden_characters,
    remove_hidden_characters,
};
use khalid_core::Config;
use khalid_lint::HiddenMark;

use crate::post_text::PostText;

/// The content tree of the `site` folder, with the hidden characters
/// taken out of every file's text when `config` asks for that.
///
/// # Errors
///
/// Returns the [`ContentError`] of [`ContentTree::walk`].
pub(crate) fn tree(site: &Path, config: &Config) -> Result<ContentTree, ContentError> {
    let tree = ContentTree::walk(site)?;
    Ok(if config.remove_hidden_characters() {
        tree.without_hidden_characters()
    } else {
        tree
    })
}

/// A whole content file's `text`, front matter and body, without its
/// hidden characters when `config` asks for that. Code in the body stays.
pub(crate) fn file<'a>(text: &'a str, config: &Config) -> Cow<'a, str> {
    if config.remove_hidden_characters() {
        remove_hidden_characters(text, TextShape::File)
    } else {
        Cow::Borrowed(text)
    }
}

/// A post or entry file about to be saved, without its hidden characters
/// when `config` asks for that, so the file on disk is clean too. The
/// whole file is cleaned, the lines the edit left alone included.
pub(crate) fn post_text(text: &mut PostText, config: &Config) {
    if let Cow::Owned(clean) = file(&text.to_text(), config)
        && let Some(parsed) = PostText::parse(&clean)
    {
        *text = parsed;
    }
}

/// The hidden characters of a post for the `hidden-characters` lint rule:
/// those in its title, search title and description, then those in its
/// markdown `body`, which starts on line `first_line` of its file. Code in
/// the body is left out.
pub(crate) fn marks(front: &PostFront, body: &str, first_line: usize) -> Vec<HiddenMark> {
    let fields = [
        ("in the title", front.title.as_deref()),
        ("in the search title", front.seo_title.as_deref()),
        ("in the description", front.description.as_deref()),
    ];
    let mut marks = Vec::new();
    for (place, text) in fields {
        let found = find_hidden_characters(text.unwrap_or_default(), TextShape::Plain);
        marks.extend(found.iter().map(|c| HiddenMark::new(named(c), place)));
    }
    for c in find_hidden_characters(body, TextShape::Markdown) {
        let line = c.line().saturating_add(first_line).saturating_sub(1);
        let place = format!("on line {line}, column {}", c.column());
        marks.push(HiddenMark::new(named(&c), place));
    }
    marks
}

/// A hidden character's name with its code point, such as
/// `zero-width space (U+200B)`.
fn named(c: &HiddenCharacter) -> String {
    format!("{} ({})", c.name(), c.code_point())
}
