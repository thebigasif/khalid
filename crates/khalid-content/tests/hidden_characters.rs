//! Hidden characters: what goes, what becomes a space, and what stays.

use std::fs;
use std::path::{Path, PathBuf};

use khalid_content::{ContentTree, TextShape, find_hidden_characters, remove_hidden_characters};

/// `relative` inside `dir`.
fn under(dir: &Path, relative: &str) -> PathBuf {
    let mut path = dir.to_path_buf();
    path.push(relative);
    path
}

fn plain(text: &str) -> String {
    remove_hidden_characters(text, TextShape::Plain).into_owned()
}

fn markdown(text: &str) -> String {
    remove_hidden_characters(text, TextShape::Markdown).into_owned()
}

#[test]
fn every_invisible_character_goes() {
    let cases = [
        ("zero-width space", "in\u{200B}visible"),
        ("zero-width joiner between letters", "in\u{200D}visible"),
        ("zero-width non-joiner between letters", "in\u{200C}visible"),
        ("byte-order mark inside text", "in\u{FEFF}visible"),
        ("soft hyphen", "in\u{00AD}visible"),
        ("word joiner", "in\u{2060}visible"),
        ("invisible times", "in\u{2062}visible"),
        ("left-to-right mark", "in\u{200E}visible"),
        ("right-to-left mark", "in\u{200F}visible"),
        ("Arabic letter mark", "in\u{061C}visible"),
        ("right-to-left override", "in\u{202E}visible\u{202C}"),
        ("left-to-right isolate", "in\u{2066}visible\u{2069}"),
        ("Mongolian vowel separator", "in\u{180E}visible"),
        ("annotation mark", "in\u{FFF9}visible"),
        ("tag characters", "in\u{E0001}\u{E0065}\u{E006E}visible"),
        ("variation selector on a letter", "in\u{FE0F}visible"),
        (
            "ideographic variation selector on a letter",
            "in\u{E0100}visible",
        ),
    ];
    for (what, text) in cases {
        assert_eq!(plain(text), "invisible", "{what}");
    }
}

#[test]
fn unusual_spaces_become_normal_spaces() {
    let cases = [
        ("no-break space", "a\u{00A0}b"),
        ("narrow no-break space", "a\u{202F}b"),
        ("en space", "a\u{2002}b"),
        ("thin space", "a\u{2009}b"),
        ("hair space", "a\u{200A}b"),
        ("medium maths space", "a\u{205F}b"),
        ("ogham space", "a\u{1680}b"),
    ];
    for (what, text) in cases {
        assert_eq!(plain(text), "a b", "{what}");
    }
}

#[test]
fn the_ideographic_space_people_type_stays() {
    assert_eq!(plain("日本\u{3000}語"), "日本\u{3000}語");
}

#[test]
fn emoji_sequences_keep_their_joiners_selectors_and_tags() {
    let kept = [
        ("woman technologist", "\u{1F469}\u{200D}\u{1F4BB}"),
        ("family", "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}"),
        ("rainbow flag", "\u{1F3F3}\u{FE0F}\u{200D}\u{1F308}"),
        ("heart on fire", "\u{2764}\u{FE0F}\u{200D}\u{1F525}"),
        ("skin tone and joiner", "\u{1F44B}\u{1F3FD}"),
        (
            "runner with skin tone",
            "\u{1F3C3}\u{1F3FD}\u{200D}\u{2640}\u{FE0F}",
        ),
        ("red heart", "\u{2764}\u{FE0F}"),
        ("keycap one", "1\u{FE0F}\u{20E3}"),
        (
            "flag of Scotland",
            "\u{1F3F4}\u{E0067}\u{E0062}\u{E0073}\u{E0063}\u{E0074}\u{E007F}",
        ),
    ];
    for (what, emoji) in kept {
        let text = format!("Look {emoji} here");
        assert_eq!(plain(&text), text, "{what}");
        assert_eq!(
            find_hidden_characters(&text, TextShape::Plain),
            Vec::new(),
            "{what}"
        );
    }
}

#[test]
fn hidden_bytes_after_an_emoji_go_and_the_emoji_stays() {
    // A second selector, or one from the ideographic range, hides data.
    let text = "Hi \u{1F600}\u{FE0F}\u{FE01}\u{E0101}\u{E0102}!";
    assert_eq!(plain(text), "Hi \u{1F600}\u{FE0F}!");
    // Tags with no black flag before them are not a flag.
    assert_eq!(plain("Hi\u{E0067}\u{E0062}\u{E007F}!"), "Hi!");
}

#[test]
fn scripts_that_need_joiners_keep_them() {
    let kept = [
        (
            "Persian non-joiner",
            "\u{0645}\u{06CC}\u{200C}\u{062E}\u{0648}\u{0627}\u{0647}\u{0645}",
        ),
        ("Urdu joiner", "\u{0644}\u{200D}\u{0627}"),
        ("Hindi half form", "\u{0915}\u{094D}\u{200D}\u{0937}"),
        ("Hindi non-joiner", "\u{0915}\u{094D}\u{200C}\u{0937}"),
        ("Malayalam chillu", "\u{0D28}\u{0D4D}\u{200D}"),
        ("Sinhala yansaya", "\u{0D9A}\u{0DCA}\u{200D}\u{0DBA}"),
        ("Bengali", "\u{09B0}\u{09CD}\u{200D}\u{09AF}"),
    ];
    for (what, word) in kept {
        let text = format!("{word} text");
        assert_eq!(plain(&text), text, "{what}");
    }
    // A joiner between a script letter and a Latin one is not the script's.
    assert_eq!(plain("\u{0645}\u{200C}a"), "\u{0645}a");
}

#[test]
fn a_variation_selector_on_a_chinese_character_stays() {
    let name = "\u{845B}\u{E0100}\u{57CE}";
    assert_eq!(plain(name), name);
    assert_eq!(plain("\u{845B}\u{E0100}\u{E0101}"), "\u{845B}\u{E0100}");
}

#[test]
fn code_stays_as_written() {
    let body = "Para\u{200B}graph with `in\u{200B}line` code.\n\n\
                ```text\nfenced\u{200B} code\n```\n\n\
                ~~~~\ntilde\u{00A0}fence\n~~~~\n\n    indented\u{200B} code\n\n\
                Two ``ticks ` in\u{200B}side`` and after\u{200B}.\n";
    let want = "Paragraph with `in\u{200B}line` code.\n\n\
                ```text\nfenced\u{200B} code\n```\n\n\
                ~~~~\ntilde\u{00A0}fence\n~~~~\n\n    indented\u{200B} code\n\n\
                Two ``ticks ` in\u{200B}side`` and after.\n";
    assert_eq!(markdown(body), want);
}

#[test]
fn an_unclosed_fence_or_backtick_reads_as_markdown_does() {
    // An unclosed fence runs to the end, so nothing after it changes.
    let fence = "Text\u{200B}\n\n```\ncode\u{200B}\nmore\u{200B}\n";
    assert_eq!(markdown(fence), "Text\n\n```\ncode\u{200B}\nmore\u{200B}\n");
    // A backtick with no partner is a plain backtick.
    assert_eq!(markdown("a ` b\u{200B}c"), "a ` bc");
    // An escaped backtick opens nothing.
    assert_eq!(markdown("\\`a\u{200B}`"), "\\`a`");
    // A list item's continuation is prose, not indented code.
    assert_eq!(markdown("- item\n    more\u{200B}\n"), "- item\n    more\n");
}

#[test]
fn a_file_is_cleaned_in_its_front_matter_and_body() {
    let file = "\u{FEFF}---\ntitle: \"Hidden\u{200B} marks\"\ndescription: A\u{202F}test\n---\n\nBody\u{00AD}text and `co\u{200B}de`.\n";
    let clean = remove_hidden_characters(file, TextShape::File);
    assert_eq!(
        clean,
        "---\ntitle: \"Hidden marks\"\ndescription: A test\n---\n\nBodytext and `co\u{200B}de`.\n"
    );
    let found = find_hidden_characters(file, TextShape::File);
    let places: Vec<(usize, usize, &str)> = found
        .iter()
        .map(|c| (c.line(), c.column(), c.name()))
        .collect();
    assert_eq!(
        places,
        [
            (1, 1, "byte-order mark"),
            (2, 15, "zero-width space"),
            (3, 15, "narrow no-break space"),
            (6, 5, "soft hyphen"),
        ]
    );
    assert_eq!(
        found
            .first()
            .map(khalid_content::HiddenCharacter::code_point)
            .as_deref(),
        Some("U+FEFF")
    );
}

#[test]
fn clean_text_is_borrowed_unchanged() {
    let text = "Plain text, café, 日本語, emoji \u{1F44D}, `code`.";
    assert!(matches!(
        remove_hidden_characters(text, TextShape::File),
        std::borrow::Cow::Borrowed(_)
    ));
}

#[test]
fn a_content_tree_reads_clean_text_and_keeps_its_hashes() {
    let site = tempfile::tempdir().unwrap();
    let posts = under(site.path(), "content/en/posts");
    fs::create_dir_all(&posts).unwrap();
    fs::write(
        under(&posts, "a.md"),
        "---\ntitle: \"A\u{200B}B\"\n---\n\nOne\u{00A0}two `x\u{200B}`.\n",
    )
    .unwrap();
    fs::write(
        under(site.path(), "facts.toml"),
        "[price]\nvalue = \"10\u{202F}€\"\n",
    )
    .unwrap();
    let raw = ContentTree::walk(site.path()).unwrap();
    let clean = raw.clone().without_hidden_characters();
    let text = |tree: &ContentTree| {
        tree.languages()[0].collections()[0].entries()[0]
            .text()
            .to_owned()
    };
    assert_eq!(
        text(&clean),
        "---\ntitle: \"AB\"\n---\n\nOne two `x\u{200B}`.\n"
    );
    assert_eq!(clean.facts(), Some("[price]\nvalue = \"10 €\"\n"));
    let hash = |tree: &ContentTree| tree.languages()[0].collections()[0].entries()[0].hash();
    assert_eq!(hash(&clean), hash(&raw));
    assert!(text(&raw).contains('\u{200B}'));
}
