//! Hidden characters, end to end: `khalid build` publishes a hand-edited
//! file clean, `khalid import` writes clean files, `khalid lint` names
//! where a file holds them and `--fix` removes them, and
//! `remove_hidden_characters = false` keeps them.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

/// A post as an AI writing tool hands it over: hidden characters in its
/// title and body, and one inside code that must stay.
const MARKED: &str = "---
title: Why internal\u{200B} links matter
date: 2026-09-14
author: asif
description: Internal links help readers and search engines find the rest of your site.
---

An internal\u{00AD} link points to [how to pick\u{202F}link text](/blog/choosing-link-text/).

Teams \u{1F469}\u{200D}\u{1F4BB} use `keep\u{200B}code` in code.
";

/// `MARKED` as Khalid saves it: the code and the emoji kept.
const CLEAN: &str = "---
title: Why internal links matter
date: 2026-09-14
author: asif
description: Internal links help readers and search engines find the rest of your site.
---

An internal link points to [how to pick link text](/blog/choosing-link-text/).

Teams \u{1F469}\u{200D}\u{1F4BB} use `keep\u{200B}code` in code.
";

const POST: &str = "content/en/posts/2026-09-14-why-internal-links-matter.md";

/// A site with the demo's settings, `extra` before them, and `MARKED`.
#[cfg(test)]
fn site(extra: &str) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let settings = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/demo-site/site.toml"
    );
    let settings = fs::read_to_string(settings).unwrap();
    fs::write(at(dir.path(), "site.toml"), format!("{extra}{settings}")).unwrap();
    fs::create_dir_all(at(dir.path(), "content/en/posts")).unwrap();
    fs::write(at(dir.path(), POST), MARKED).unwrap();
    dir
}

#[cfg(test)]
fn at(base: &Path, rel: &str) -> PathBuf {
    let mut path = base.to_path_buf();
    path.push(rel);
    path
}

/// Runs `khalid --site <site>` with `args`, and returns the exit code and
/// what it printed on standard output.
#[cfg(test)]
fn khalid(site: &Path, args: &[&str]) -> (i32, String) {
    let output = Command::new(env!("CARGO_BIN_EXE_khalid"))
        .args(["--site", site.to_str().unwrap()])
        .args(args)
        .output()
        .unwrap();
    let printed = String::from_utf8_lossy(&output.stdout).into_owned();
    let said = String::from_utf8_lossy(&output.stderr);
    (output.status.code().unwrap(), format!("{printed}{said}"))
}

/// The built page of the post.
#[cfg(test)]
fn built_post(site: &Path) -> String {
    fs::read_to_string(at(site, "public/why-internal-links-matter/index.html")).unwrap()
}

#[test]
fn build_publishes_a_hand_edited_file_clean_and_leaves_the_file() {
    let site = site("");
    let (code, said) = khalid(site.path(), &["build"]);
    assert_eq!(code, 0, "{said}");
    let page = built_post(site.path());
    assert!(page.contains("Why internal links matter"), "{page}");
    assert!(page.contains("An internal link points to"), "{page}");
    assert!(page.contains("how to pick link text"), "{page}");
    assert!(page.contains("\u{1F469}\u{200D}\u{1F4BB}"), "emoji stays");
    assert!(page.contains("keep\u{200B}code"), "code stays");
    assert_eq!(page.matches('\u{200B}').count(), 1, "only the code's");
    assert!(!page.contains('\u{00AD}') && !page.contains('\u{202F}'));
    let file = fs::read_to_string(at(site.path(), POST)).unwrap();
    assert_eq!(file, MARKED, "a build never writes into content/");
}

#[test]
fn the_site_can_keep_hidden_characters_in_what_it_publishes() {
    let site = site("remove_hidden_characters = false\n");
    let (code, said) = khalid(site.path(), &["build"]);
    assert_eq!(code, 0, "{said}");
    let page = built_post(site.path());
    assert!(page.contains("An internal\u{00AD} link"), "{page}");
}

#[test]
fn lint_names_the_hidden_characters_and_fix_removes_them() {
    let site = site("");
    let (code, printed) = khalid(site.path(), &["lint", "--json"]);
    assert_eq!(code, 0, "{printed}");
    let json: Value = serde_json::from_str(&printed).unwrap();
    let finding = json["findings"]
        .as_array()
        .unwrap()
        .iter()
        .find(|finding| finding["rule"] == "hidden-characters")
        .unwrap_or_else(|| panic!("{json}"));
    assert_eq!(finding["severity"], "info");
    assert_eq!(
        finding["subject"],
        "3 hidden characters: zero-width space (U+200B) in the title, \
         soft hyphen (U+00AD) on line 8, column 12, \
         narrow no-break space (U+202F) on line 8, column 41"
    );

    let (code, printed) = khalid(site.path(), &["lint", "--fix", "--json"]);
    assert_eq!(code, 0, "{printed}");
    let json: Value = serde_json::from_str(&printed).unwrap();
    assert_eq!(json["fixed"][0]["rule"], "hidden-characters");
    assert_eq!(
        json["fixed"][0]["change"],
        "Removed 3 hidden characters that people do not type."
    );
    assert_eq!(fs::read_to_string(at(site.path(), POST)).unwrap(), CLEAN);
    let findings = json["findings"].as_array().unwrap();
    assert!(
        findings.iter().all(|f| f["rule"] != "hidden-characters"),
        "{json}"
    );
}

#[test]
fn a_markdown_import_writes_clean_files() {
    let site = site("");
    fs::remove_file(at(site.path(), POST)).unwrap();
    let folder = at(site.path(), "old-blog/_posts");
    fs::create_dir_all(&folder).unwrap();
    let post = "---\ntitle: Why\u{200B} rye\n---\nRye\u{2060} needs\u{00A0}time.\n";
    fs::write(at(&folder, "2024-03-12-why-rye.md"), post).unwrap();
    let export = at(site.path(), "old-blog");
    let (code, printed) = khalid(
        site.path(),
        &["import", "markdown", export.to_str().unwrap()],
    );
    assert_eq!(code, 0, "{printed}");
    let written = ["content/en/posts", "drafts/en"]
        .iter()
        .filter_map(|folder| fs::read_dir(at(site.path(), folder)).ok())
        .flatten()
        .map(|entry| fs::read_to_string(entry.unwrap().path()).unwrap())
        .find(|text| text.contains("rye"))
        .unwrap_or_else(|| panic!("{printed}"));
    assert!(written.contains("title: \"Why rye\"\n"), "{written}");
    assert!(written.contains("Rye needs time."), "{written}");
}
