//! The pages `khalid serve` renders, checked on the demo site.

use std::fs;
use std::path::{Path, PathBuf};

use std::sync::Arc;

use chrono::{TimeZone, Utc};
use khalid_api::post_password::NewPassword;
use khalid_content::ContentTree;
use khalid_core::{Config, Environment, FixedClock, SystemClock};
use khalid_routes::Routes;

use super::{Assets, ContentFeed, Render, SiteContent, SitePages, read_content};

fn fixture(name: &str) -> PathBuf {
    let mut path = Path::new(env!("CARGO_MANIFEST_DIR")).to_path_buf();
    path.push("../../fixtures");
    path.push(name);
    path
}

fn pages(site: &Path) -> SitePages {
    let config = Config::load(site, &Environment::empty()).unwrap();
    let routes = Routes::load(site).unwrap();
    SitePages::new(site, config, routes, None, Arc::new(SystemClock)).unwrap()
}

#[test]
fn a_saved_broken_wikilink_stops_the_render_and_names_its_file_and_line() {
    let site = fixture("invalid/content-broken-wikilink");
    let message = pages(&site).render_all().unwrap_err();
    let what = message.what();
    assert!(
        what.ends_with("why-links-matter.md, line 10: [[link-equity]] matches no post, page or glossary term in en."),
        "{what}"
    );
}

#[test]
fn the_first_pages_are_the_full_renders_home_pages_and_stylesheet() {
    let site = demo_copy();
    let content = read_content(&ContentTree::walk(site.path()).unwrap()).unwrap();
    let source = pages(site.path());
    let first = source.render_first(&content).unwrap();
    let all = source.render_all().unwrap().pages;
    let paths: Vec<&str> = first.iter().map(|page| page.path().as_str()).collect();
    let sheets = paths
        .iter()
        .filter(|path| path.starts_with("/blog/assets/site."))
        .count();
    assert!(
        sheets >= 2,
        "the whole stylesheet and the homes' own: {paths:?}"
    );
    assert_eq!(paths.len() - sheets, 3, "the script, two homes: {paths:?}");
    assert!(
        paths
            .iter()
            .any(|path| path.starts_with("/blog/assets/reader."))
    );
    assert!(paths.contains(&"/blog/"), "{paths:?}");
    assert!(paths.contains(&"/blog/de/"), "{paths:?}");
    for page in &first {
        assert!(all.contains(page), "{} differs", page.path().as_str());
    }
    // The demo's lead image is on its home card from the first answer.
    let home = first.iter().find(|page| page.path().as_str() == "/blog/");
    let home = String::from_utf8_lossy(&home.unwrap().body().unwrap()).into_owned();
    assert!(home.contains("alt=\"A bar chart of page weight by part\""));
}

#[test]
fn served_pages_link_each_wikilink() {
    let pages = pages(&fixture("demo-site")).render_all().unwrap().pages;
    let link = "<a href=\"/blog/glossary/topical-authority/\">Topical authority</a>";
    // The sitemap page links every page and the glossary every term, so
    // only bodies count.
    let linking = pages
        .iter()
        .filter(|page| !["/blog/sitemap/", "/blog/glossary/"].contains(&page.path().as_str()))
        .filter(|page| String::from_utf8_lossy(&page.body().unwrap()).contains(link));
    assert_eq!(linking.count(), 2);
}

#[test]
fn the_checked_content_renders_the_same_pages_as_the_folder() {
    let demo = fixture("demo-site");
    let tree = ContentTree::walk(&demo).unwrap();
    let content = read_content(&tree).unwrap();
    let assets = Assets::of(&tree);
    assert_ne!(assets, Assets::default(), "the demo has a folder post");
    drop(tree);
    let source = pages(&demo);
    let given = source.render_content(&content, assets).unwrap();
    let read = source.render_all().unwrap();
    assert!(given.pages.len() > 10, "{} pages", given.pages.len());
    assert_eq!(given.pages, read.pages);
    assert_eq!(given.not_found, read.not_found);
    assert_eq!(given.moves, read.moves);
}

#[test]
fn the_start_render_finishing_after_a_saved_one_hands_on_nothing() {
    let site = demo_copy();
    let checked = read_content(&ContentTree::walk(site.path()).unwrap()).unwrap();
    let config = Config::load(site.path(), &Environment::empty()).unwrap();
    let routes = Routes::load(site.path()).unwrap();
    let (feed, mut catalogs) = ContentFeed::for_tests();
    let clock = Arc::new(SystemClock);
    let source = SitePages::new(site.path(), config, routes, Some(feed), clock).unwrap();
    // A post saved while the start render of the checked content runs.
    let mut file = site.path().to_path_buf();
    file.push("content/en/posts/2026-10-30-a-saved-post.md");
    let text = "---\ntitle: A saved post\nslug: a-saved-post\ndate: 2026-10-30\nauthor: lena-vogt\ncategory: technical-seo\n---\n\nSaved while serve started, beside [what a sitemap does](/blog/what-a-sitemap-does/).\n";
    fs::write(&file, text).unwrap();
    source.render_all().unwrap();
    let saved = catalogs
        .try_recv()
        .expect("the saved render hands on its catalog");
    let posts = outlined(&source);
    assert_eq!(saved.index.posts.len(), checked.posts.len() + 1);

    // The start render, of content read before the save, finishes last.
    source.render_content(&checked, Assets::default()).unwrap();
    assert!(
        catalogs.try_recv().is_err(),
        "older content would undo the save"
    );
    assert_eq!(outlined(&source), posts);
}

#[test]
fn the_start_render_finishing_after_a_saved_one_keeps_its_gate_and_search_pages() {
    let site = demo_copy();
    let checked = read_content(&ContentTree::walk(site.path()).unwrap()).unwrap();
    let source = pages(site.path());
    // A post locked with a password while the start render runs.
    let post = Path::new("content/en/posts/2026-09-14-why-internal-links-matter.md");
    let mut file = site.path().to_path_buf();
    file.push(post);
    let hash = NewPassword::try_new("a test password".to_owned()).unwrap();
    let line = format!(
        "---\npassword_hash: \"{}\"\n",
        hash.hash().unwrap().as_str()
    );
    let text = fs::read_to_string(&file)
        .unwrap()
        .replacen("---\n", &line, 1);
    fs::write(&file, text).unwrap();
    source.render_all().unwrap();
    assert!(source.gate().guards(post), "the saved render locks it");
    // Emptied, so any write by an older render shows.
    source.0.searches.lock().unwrap().clear();

    // The start render, of content read before the save, finishes last.
    source.render_content(&checked, Assets::default()).unwrap();
    assert!(source.gate().guards(post), "older content would unlock it");
    assert!(source.0.searches.lock().unwrap().is_empty());
}

fn copy_dir(from: &Path, into: &Path) {
    fs::create_dir_all(into).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let mut target = into.to_path_buf();
        target.push(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy_dir(&entry.path(), &target);
        } else {
            fs::copy(entry.path(), &target).unwrap();
        }
    }
}

/// The paths of the posts the last full render of `source` read.
fn outlined(source: &SitePages) -> Vec<PathBuf> {
    let outline = source.0.outline.lock().unwrap();
    outline
        .content
        .posts
        .iter()
        .map(|doc| doc.path.clone())
        .collect()
}

/// The demo site in a folder of its own, which a test may edit.
fn demo_copy() -> tempfile::TempDir {
    let site = tempfile::tempdir().unwrap();
    copy_dir(&fixture("demo-site"), site.path());
    site
}

/// Whether the file at `path` in `site` holds a wikilink.
fn links_a_term(site: &Path, path: &Path) -> bool {
    let mut file = site.to_path_buf();
    file.push(path);
    fs::read_to_string(file).unwrap().contains("[[")
}

#[test]
fn each_saved_post_alone_renders_the_page_the_full_render_makes() {
    let site = demo_copy();
    let source = pages(site.path());
    let unread = vec![PathBuf::from(
        "content/en/posts/2026-09-28-what-a-sitemap-does.md",
    )];
    assert_eq!(
        source.render_saved(&unread).unwrap(),
        None,
        "no full render yet"
    );

    let all = source.render_all().unwrap().pages;
    let (linking, posts): (Vec<PathBuf>, Vec<PathBuf>) = outlined(&source)
        .into_iter()
        .partition(|path| links_a_term(site.path(), path));
    assert_eq!(posts.len(), 6, "{posts:?}");
    for post in &posts {
        let saved = source.render_saved(std::slice::from_ref(post)).unwrap();
        let saved = saved.unwrap_or_else(|| panic!("{} alone", post.display()));
        let html = saved
            .iter()
            .filter(|page| !page.path().as_str().contains("/assets/"))
            .count();
        assert_eq!(html, 2, "the post and its translation");
        for page in &saved {
            assert!(all.contains(page), "{} differs", page.path().as_str());
        }
    }
    assert_eq!(linking.len(), 4, "{linking:?}");
    assert_eq!(source.render_saved(&linking).unwrap(), None, "a wikilink");
    let author = vec![PathBuf::from("content/en/authors/asif.md")];
    assert_eq!(source.render_saved(&author).unwrap(), None);
}

#[test]
fn a_saved_edit_that_changes_the_related_posts_renders_the_next_full_render_page() {
    let site = demo_copy();
    let source = pages(site.path());
    source.render_all().unwrap();
    let post = PathBuf::from("content/en/posts/2026-09-28-what-a-sitemap-does.md");
    let mut file = site.path().to_path_buf();
    file.push(&post);
    let text = fs::read_to_string(&file).unwrap();
    let edited = text.replace(
        "title: What a sitemap does,",
        "title: What a sitemap is for,",
    );
    let link = "\nSee [the topic cluster plan](/blog/planning-a-topic-cluster/).\n";
    fs::write(&file, format!("{edited}{link}")).unwrap();

    let saved = source.render_saved(&[post]).unwrap().unwrap();
    let all = source.render_all().unwrap().pages;
    let page = saved
        .iter()
        .find(|page| page.path().as_str() == "/blog/what-a-sitemap-does/")
        .unwrap();
    let body = page.body().unwrap();
    let html = String::from_utf8_lossy(&body);
    assert!(html.contains("What a sitemap is for"), "the edit shows");
    assert!(all.contains(page), "the saved page is the full render's");
}

#[test]
fn a_post_saved_before_the_first_full_render_ends_shows_alone() {
    let site = demo_copy();
    let tree = ContentTree::walk(site.path()).unwrap();
    let (content, assets) = (read_content(&tree).unwrap(), Assets::of(&tree));
    let source = pages(site.path());
    source.outline_start(&content, &assets);
    let post = PathBuf::from("content/en/posts/2026-09-28-what-a-sitemap-does.md");
    let mut file = site.path().to_path_buf();
    file.push(&post);
    let text = fs::read_to_string(&file).unwrap();
    fs::write(&file, format!("{text}\nSaved while serve started.\n")).unwrap();

    let saved = source.render_saved(std::slice::from_ref(&post)).unwrap();
    let saved = saved.expect("shown before the start render ends");
    let page = saved
        .iter()
        .find(|page| page.path().as_str() == "/blog/what-a-sitemap-does/")
        .unwrap();
    let body = page.body().unwrap();
    assert!(String::from_utf8_lossy(&body).contains("Saved while serve started."));

    // The full render's outline stays once it has handed one on.
    source.render_all().unwrap();
    let posts = outlined(&source);
    source.outline_start(&SiteContent::default(), &Assets::default());
    assert_eq!(outlined(&source), posts);
}

#[test]
fn a_served_feed_with_no_posts_is_dated_by_the_given_clock() {
    let site = demo_copy();
    // The German glossary links German posts, so it goes with them.
    for folder in ["content/de/posts", "content/de/glossary"] {
        let mut path = site.path().to_path_buf();
        path.push(folder);
        fs::remove_dir_all(path).unwrap();
    }
    let config = Config::load(site.path(), &Environment::empty()).unwrap();
    let routes = Routes::load(site.path()).unwrap();
    let launch = Utc.with_ymd_and_hms(2026, 10, 26, 9, 0, 0).unwrap();
    let clock = Arc::new(FixedClock::new(launch));
    let source = SitePages::new(site.path(), config, routes, None, clock).unwrap();
    let pages = source.render_all().unwrap().pages;
    let feed = pages
        .iter()
        .find(|page| page.path().as_str() == "/blog/de/feed.xml")
        .unwrap();
    let rss = String::from_utf8_lossy(&feed.body().unwrap()).into_owned();
    assert!(
        rss.contains("<lastBuildDate>Mon, 26 Oct 2026 09:00:00 +0000</lastBuildDate>"),
        "{rss}"
    );
}

/// The text of the page at `path` among `pages`.
fn text_at(pages: &[khalid_server::Page], path: &str) -> String {
    let page = pages.iter().find(|page| page.path().as_str() == path);
    String::from_utf8_lossy(&page.unwrap().body().unwrap()).into_owned()
}

#[test]
fn a_full_render_reads_changed_settings_and_keeps_them_when_the_file_breaks() {
    let site = demo_copy();
    let source = pages(site.path());
    source.reload_with(Environment::empty(), None);
    let mut file = site.path().to_path_buf();
    file.push("site.toml");
    let settings = fs::read_to_string(&file).unwrap();
    let intro = "Two people write Field Notes, in Berlin.";
    let added = format!("{settings}\n[seo.llms_txt]\nintro = \"{intro}\"\n");
    fs::write(&file, added).unwrap();
    let pages = source.render_all().unwrap().pages;
    assert!(text_at(&pages, "/blog/llms.txt").contains(intro));
    fs::write(&file, format!("{settings}\nname = [\n")).unwrap();
    let pages = source.render_all().unwrap().pages;
    assert!(text_at(&pages, "/blog/llms.txt").contains(intro));
}

#[test]
fn an_edit_to_the_facts_file_alone_shows_at_the_next_full_render() {
    let site = demo_copy();
    let source = pages(site.path());
    let mut facts = site.path().to_path_buf();
    facts.push("facts.toml");
    let fact =
        |value: &str| format!("[pro-plan-price]\nvalue = \"{value}\"\nchecked = 2026-09-01\n");
    fs::write(&facts, fact("29 USD a month")).unwrap();
    let mut post = site.path().to_path_buf();
    post.push("content/en/posts/2026-09-28-what-a-sitemap-does.md");
    let text = fs::read_to_string(&post).unwrap();
    fs::write(
        &post,
        format!("{text}\nPro costs [[fact:pro-plan-price]].\n"),
    )
    .unwrap();
    let pages = source.render_all().unwrap().pages;
    assert!(text_at(&pages, "/blog/what-a-sitemap-does/").contains("Pro costs 29 USD a month."));

    // The watch hands the saved facts.toml on, which is no post, so it
    // waits for the full render, which reads the facts again.
    let saved = [PathBuf::from("facts.toml")];
    assert_eq!(source.render_saved(&saved).unwrap(), None);
    fs::write(&facts, fact("35 USD a month")).unwrap();
    let pages = source.render_all().unwrap().pages;
    assert!(text_at(&pages, "/blog/what-a-sitemap-does/").contains("Pro costs 35 USD a month."));
}
