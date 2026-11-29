//! The rule on the hidden characters AI writing tools leave in a post,
//! such as zero-width spaces, which people do not type.

use crate::{Hit, LintPost, Rule, RuleId, Severity, SiteView};

/// How many hidden characters a finding names before it counts the rest.
const NAMED: usize = 3;

/// The post's text holds hidden characters, such as zero-width spaces.
/// Khalid takes them out of what it publishes unless the site turns that
/// off, and `khalid lint --fix` takes them out of the file. A tip, since
/// the published page is clean either way by default.
#[derive(Debug)]
pub(crate) struct HiddenCharacters;

impl Rule for HiddenCharacters {
    fn id(&self) -> RuleId {
        RuleId::new("hidden-characters")
    }

    fn default_severity(&self) -> Severity {
        Severity::Info
    }

    fn check(&self, post: &LintPost, _site: &dyn SiteView) -> Vec<Hit> {
        let found = &post.hidden_characters;
        if found.is_empty() {
            return Vec::new();
        }
        let mut named: Vec<String> = found
            .iter()
            .take(NAMED)
            .map(|mark| format!("{} {}", mark.name, mark.place))
            .collect();
        let rest = found.len().saturating_sub(NAMED);
        if rest > 0 {
            named.push(format!("{rest} more"));
        }
        let count = match found.len() {
            1 => "1 hidden character".to_owned(),
            many => format!("{many} hidden characters"),
        };
        vec![Hit::about(format!("{count}: {}", named.join(", ")))]
    }
}

#[cfg(test)]
mod tests {
    use khalid_core::{Locale, Slug};

    use super::*;
    use crate::{HiddenMark, LintSite};

    fn post(marks: usize) -> LintPost {
        let mut post = LintPost::new(Locale::try_new("en").unwrap(), Slug::try_new("a").unwrap());
        post.hidden_characters = (1..=marks)
            .map(|line| HiddenMark::new("zero-width space (U+200B)", format!("on line {line}")))
            .collect();
        post
    }

    fn subjects(post: &LintPost) -> Vec<String> {
        let site = LintSite::default();
        let hits = HiddenCharacters.check(post, &site);
        hits.iter()
            .map(|hit| hit.subject().unwrap_or_default().to_owned())
            .collect()
    }

    #[test]
    fn a_clean_post_passes() {
        assert_eq!(subjects(&post(0)), Vec::<String>::new());
    }

    #[test]
    fn one_finding_names_the_first_three_and_counts_the_rest() {
        assert_eq!(
            subjects(&post(1)),
            ["1 hidden character: zero-width space (U+200B) on line 1"]
        );
        assert_eq!(
            subjects(&post(5)),
            [
                "5 hidden characters: zero-width space (U+200B) on line 1, zero-width space (U+200B) on line 2, zero-width space (U+200B) on line 3, 2 more"
            ]
        );
    }
}
