//! The Khalid linter: rules that refuse a weak post and explain why.
//!
//! This crate owns the rule engine, every rule and every message. A rule reads
//! a [`LintPost`] and the rest of the site through [`SiteView`], and each
//! finding carries a [`Message`] of three plain sentences from the catalogue
//! file: what is wrong, why it matters, what to do. Severities come from
//! `lint.toml` through [`LintConfig`]; a [`Severity::Block`] finding stops a
//! post from being published.
//!
//! The `SerpDad` backend runs the same rules on its own drafts, so this crate must
//! not know about files on disk, HTTP, SQL, templates or the other Khalid
//! crates. It depends on `khalid-core` only, for shared identifiers. The
//! content track builds the input model from its own types (ADR 0019).

mod address;
mod analysis;
mod blocking;
mod brief;
mod builtin;
mod catalogue;
mod collections;
mod complex;
mod entries;
mod facts;
mod finding;
mod focus;
mod focus_shape;
mod focus_spread;
mod gate;
mod german;
mod guides;
mod headings;
mod hidden;
mod inclusive;
mod link_graph;
mod link_hygiene;
mod link_targets;
mod link_text;
mod lint_config;
mod lint_error;
mod lint_post;
mod lint_site;
mod linter;
mod own_hosts;
mod page_checks;
mod page_kind;
mod page_or_section;
mod page_shape;
mod readability;
mod reading;
mod rule;
mod score;
mod secondary;
mod severity;
mod shingles;
mod site_content;
mod site_keywords;
mod site_links;
mod site_sections;
mod site_trust;
mod snippet;
mod statistics;
mod stem;
mod structure;
mod thresholds;
mod title_width;
mod topics;
mod voice;
mod words;
mod writing;

pub use address::flags_slug_part;
pub use analysis::{Analysis, ProminentWord};
pub use catalogue::{Catalogue, Message};
pub use entries::{EntryKind, LintEntry};
pub use finding::{Finding, Location, LocationKind};
pub use gate::{PublishGate, Verdict};
pub use guides::{GUIDE_PAGE, rules_page};
pub use lint_config::LintConfig;
pub use lint_error::LintError;
pub use lint_post::{
    Cluster, ClusterRole, FormDestination, Heading, HeadingLevel, HiddenMark, Image, LinkKind,
    LintBrief, LintForm, LintLink, LintPost, SectionShape, StructuredDataGap,
};
pub use lint_site::{
    GlossaryTerm, KnownPaths, LintCollection, LintFact, LintRedirect, LintSite, PageRef, SiteView,
};
pub use linter::{Linter, Report};
pub use page_kind::PageKind;
pub use rule::{EntryRule, Hit, Rule, RuleId, SiteRule};
pub use score::{Loss, Score};
pub use severity::Severity;
pub use thresholds::Thresholds;
