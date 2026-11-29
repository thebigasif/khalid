//! The Admin API's posts lose the hidden characters AI writing tools leave,
//! which is also what the editor and the MCP server save through, unless
//! `remove_hidden_characters = false` keeps them.

use khalid_api::resources::NonBlank;

use super::*;

/// A copy of the demo site, with `extra` added to its `site.toml`.
fn demo_with(extra: &str) -> (tempfile::TempDir, SitePosts) {
    let (site, _) = demo();
    let settings = within(site.path(), "site.toml");
    let text = fs::read_to_string(&settings).unwrap();
    fs::write(&settings, format!("{extra}{text}")).unwrap();
    let config = Config::load(site.path(), &Environment::empty()).unwrap();
    let clock = FixedClock::new(Utc.with_ymd_and_hms(2026, 10, 26, 9, 0, 0).unwrap());
    let posts = SitePosts::new(site.path(), config, clock);
    (site, posts)
}

/// A draft as an AI writing tool hands it over: hidden characters in its
/// excerpt and body, and one inside code that must stay.
fn marked_draft() -> PostDraft {
    let markdown = "Anchor\u{200B} text is the\u{202F}visible words of a link.\n\n\
        Read [why internal links matter](/blog/why-internal-links-matter/) first.\n\n\
        ```text\nkeep\u{200B}this\n```";
    PostDraft::new("Choosing anchor text", None, markdown)
        .with_author(Some(Slug::try_new("asif").unwrap()))
        .with_excerpt(NonBlank::try_new("How to pick\u{00AD} link words."))
}

#[test]
fn a_new_post_is_saved_without_hidden_characters() {
    let (site, posts) = demo();
    let made = posts.0.create_now(&marked_draft(), "k", None).unwrap();
    let file = within(site.path(), "drafts/en/choosing-anchor-text.md");
    let text = fs::read_to_string(&file).unwrap();
    assert!(
        text.contains("Anchor text is the visible words of a link."),
        "{text}"
    );
    assert!(
        text.contains("description: \"How to pick link words.\"\n"),
        "{text}"
    );
    assert!(text.contains("keep\u{200B}this"), "code stays: {text}");
    assert_eq!(text.matches('\u{200B}').count(), 1, "{text}");
    assert!(made.markdown().starts_with("Anchor text is the visible"));
}

#[tokio::test]
async fn an_edit_saves_the_whole_file_without_hidden_characters() {
    let (site, posts) = demo();
    let made = posts.create(good_draft(), "k", None).await.unwrap();
    let file = within(site.path(), "drafts/en/choosing-anchor-text.md");
    // A hand edit left a hidden character in a field the edit leaves alone.
    let text = fs::read_to_string(&file).unwrap();
    let text = text.replace(
        "author: asif\n",
        "author: asif\nseo_title: \"Anchor\u{2060} text\"\n",
    );
    fs::write(&file, text).unwrap();
    let read = posts.get(made.id()).await.unwrap().unwrap();
    let markdown = format!("{}\n\nOne\u{FEFF} more\u{200E} line.", read.markdown());
    let change = edit(json!({"markdown": markdown, "updated_at": read.updated_at()}));
    let saved = posts.update(made.id(), change, "k").await.unwrap();
    let text = fs::read_to_string(&file).unwrap();
    assert!(text.contains("\nOne more line.\n"), "{text}");
    assert!(text.contains("seo_title: \"Anchor text\"\n"), "{text}");
    assert!(saved.markdown().ends_with("One more line."));
}

#[tokio::test]
async fn emoji_and_scripts_that_need_joiners_are_saved_as_written() {
    let (site, posts) = demo();
    let made = posts.create(good_draft(), "k", None).await.unwrap();
    let kept = "Team \u{1F469}\u{200D}\u{1F4BB} and \u{0645}\u{06CC}\u{200C}\u{062E}\u{0648}\u{0627}\u{0647}\u{0645}.";
    let markdown = format!("{}\n\n{kept}", made.markdown());
    let change = edit(json!({"markdown": markdown, "updated_at": made.updated_at()}));
    posts.update(made.id(), change, "k").await.unwrap();
    let file = within(site.path(), "drafts/en/choosing-anchor-text.md");
    assert!(fs::read_to_string(&file).unwrap().contains(kept));
}

#[test]
fn the_site_can_keep_hidden_characters() {
    let (site, posts) = demo_with("remove_hidden_characters = false\n");
    posts.0.create_now(&marked_draft(), "k", None).unwrap();
    let file = within(site.path(), "drafts/en/choosing-anchor-text.md");
    let text = fs::read_to_string(&file).unwrap();
    assert!(
        text.contains("Anchor\u{200B} text is the\u{202F}visible"),
        "{text}"
    );
    assert!(text.contains("pick\u{00AD} link"), "{text}");
}

#[tokio::test]
async fn linting_names_where_a_file_holds_hidden_characters() {
    let (site, posts) = demo_with("remove_hidden_characters = false\n");
    posts.create(marked_draft(), "k", None).await.unwrap();
    let report = posts
        .lint("en.choosing-anchor-text")
        .await
        .unwrap()
        .unwrap();
    let file = within(site.path(), "drafts/en/choosing-anchor-text.md");
    let text = fs::read_to_string(&file).unwrap();
    let line = text
        .lines()
        .position(|line| line.starts_with("Anchor\u{200B}"))
        .unwrap()
        + 1;
    let found: Vec<&str> = report
        .findings()
        .iter()
        .filter(|finding| finding.rule().as_str() == "hidden-characters")
        .filter_map(|finding| finding.location().subject.as_deref())
        .collect();
    assert_eq!(
        found,
        [format!(
            "3 hidden characters: soft hyphen (U+00AD) in the description, \
             zero-width space (U+200B) on line {line}, column 7, \
             narrow no-break space (U+202F) on line {line}, column 20"
        )]
    );
}
