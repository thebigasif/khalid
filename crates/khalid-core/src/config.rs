//! Settings, read once when Khalid starts.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::Deserialize;

use crate::mail_settings::MailTable;
use crate::search_console_settings::SearchConsoleTable;
use crate::toml_location::{field_of, line_of, line_of_key, line_of_key_in};
use crate::{
    AbsoluteUrl, AdminFolder, AiPageSettings, AiSettings, AlertSettings, Announcement,
    CommentSettings, Environment, LimitSettings, Locale, LogSettings, MailSettings, MediaSettings,
    NavSettings, ParseUrlError, PrivacySettings, Reader, ReaderSwitch, SearchConsoleSettings,
    SeoSettings, SiteCode, SlugMode, TemplateChoice, VisitorLogSettings,
};

/// Every setting Khalid reads, checked once at start and then passed by
/// reference (RULES.md BL-RUN-2).
///
/// It comes from `site.toml` in the site folder, then the environment, which
/// wins. No other module reads either source itself.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Config {
    name: String,
    address: AbsoluteUrl,
    mount: String,
    admin_folder: AdminFolder,
    mode: Mode,
    slugs: SlugMode,
    default_language: Locale,
    languages: Vec<Locale>,
    seo: SeoSettings,
    reader: Reader,
    reader_written: Vec<ReaderSwitch>,
    template: TemplateChoice,
    nav: NavSettings,
    announcement: Option<Announcement>,
    media: MediaSettings,
    mail: Option<MailSettings>,
    alerts: AlertSettings,
    code: SiteCode,
    privacy: PrivacySettings,
    search_console: Option<SearchConsoleSettings>,
    visitor_log: VisitorLogSettings,
    limits: LimitSettings,
    comments: CommentSettings,
    log: LogSettings,
    preview_link_lifetime: Duration,
    trash_days: Option<u16>,
    ai: AiSettings,
    ghost_content_api: bool,
    remove_hidden_characters: bool,
}

/// Whether Khalid runs a server, writes plain HTML, or leaves the pages to
/// another app (ADR "headless is a mode").
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    /// Khalid serves the site and every server feature works.
    #[default]
    Server,
    /// Khalid writes plain HTML to `public/`, and server features are locked.
    Static,
    /// Another app renders the pages from the Content API. Khalid serves the
    /// API, feeds, sitemaps and redirects, and makes no HTML page.
    Headless,
}

impl Mode {
    /// Whether Khalid renders the site's HTML pages with its theme.
    pub fn has_pages(self) -> bool {
        match self {
            Self::Server | Self::Static => true,
            Self::Headless => false,
        }
    }
}

/// `site.toml` as written, before the checks that span several fields.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SiteFile {
    name: String,
    address: AbsoluteUrl,
    #[serde(default = "root_mount")]
    mount: String,
    #[serde(default)]
    admin_folder: AdminFolder,
    #[serde(default)]
    mode: Mode,
    #[serde(default)]
    slugs: SlugMode,
    default_language: Locale,
    languages: Vec<Locale>,
    #[serde(default)]
    seo: SeoSettings,
    #[serde(default)]
    reader: Reader,
    #[serde(default)]
    template: TemplateChoice,
    #[serde(default)]
    nav: NavSettings,
    announcement: Option<Announcement>,
    #[serde(default)]
    media: MediaSettings,
    mail: Option<MailTable>,
    #[serde(default)]
    alerts: AlertSettings,
    #[serde(default)]
    code: SiteCode,
    #[serde(default)]
    privacy: PrivacySettings,
    search_console: Option<SearchConsoleTable>,
    #[serde(default)]
    visitor_log: VisitorLogSettings,
    #[serde(default)]
    limits: LimitSettings,
    #[serde(default)]
    comments: CommentSettings,
    #[serde(default)]
    log: LogSettings,
    #[serde(default)]
    ai: AiSettings,
    #[serde(default)]
    ghost_content_api: bool,
    remove_hidden_characters: Option<bool>,
    preview_link_days: Option<u64>,
    preview_link_hours: Option<u64>,
    #[serde(default = "default_trash_days")]
    trash_days: u16,
}

/// The value of the process's environment variable `name`, or `None` when
/// it is unset or not Unicode. Only [`crate::Environment::from_process`]
/// calls it; it lives here because this file is where settings are read
/// once at start (BL-RUN-2).
pub(crate) fn process_variable(name: &str) -> Option<String> {
    #[expect(
        clippy::disallowed_methods,
        reason = "the one place that reads the environment (BL-RUN-2)"
    )]
    let value = std::env::var(name);
    value.ok()
}

fn root_mount() -> String {
    "/".to_owned()
}

/// An hour, the shortest a preview link may work and its unit.
const HOUR: u64 = 3600;

/// The longest a preview link may work, 30 days, in hours.
const MOST_HOURS: u64 = 30 * 24;

/// How long a preview link works when `site.toml` does not say, 7 days.
const DEFAULT_HOURS: u64 = 7 * 24;

/// How many days a deleted post waits in the trash when `site.toml` does
/// not say.
const DEFAULT_TRASH_DAYS: u16 = 30;

/// The most days `trash_days` may set, ten years.
const MOST_TRASH_DAYS: u16 = 3650;

fn default_trash_days() -> u16 {
    DEFAULT_TRASH_DAYS
}

/// The preview link lifetime `file` sets, or the key it is set under and
/// what is wrong with it.
fn preview_lifetime(file: &SiteFile) -> Result<Duration, (&'static str, &'static str)> {
    const RANGE: &str =
        "a preview link works for 1 hour to 30 days, so use 1 to 30 days or 1 to 720 hours";
    let (key, hours) = match (file.preview_link_days, file.preview_link_hours) {
        (Some(_), Some(_)) => {
            let both = "set preview_link_days or preview_link_hours, not both";
            return Err(("preview_link_hours", both));
        }
        (Some(days), None) => ("preview_link_days", days.saturating_mul(24)),
        (None, Some(hours)) => ("preview_link_hours", hours),
        (None, None) => ("", DEFAULT_HOURS),
    };
    if !(1..=MOST_HOURS).contains(&hours) {
        return Err((key, RANGE));
    }
    Ok(Duration::from_secs(hours.saturating_mul(HOUR)))
}

/// The first mistake in where `file` mounts the site and which languages it
/// names, as the key it is under and what is wrong, or `None`.
fn layout_mistake(file: &SiteFile) -> Option<(&'static str, &'static str)> {
    let mount = &file.mount;
    if !mount.starts_with('/') || !mount.ends_with('/') || mount.contains("//") {
        return Some((
            "mount",
            "the mount path must start and end with /, like /blog/",
        ));
    }
    let folder = file.admin_folder.as_str();
    if file
        .languages
        .iter()
        .any(|language| language.as_str() == folder)
    {
        let problem = "the admin folder cannot be a language code, since that language's pages answer there; pick another name, like studio";
        return Some(("admin_folder", problem));
    }
    if file.languages.is_empty() {
        return Some(("languages", "the site needs at least one language"));
    }
    if !file.languages.contains(&file.default_language) {
        return Some((
            "default_language",
            "the default language must be one of languages",
        ));
    }
    let bar = file.announcement.iter().filter_map(|a| a.language.as_ref());
    let unknown = (file.nav.languages().chain(bar)).any(|l| !file.languages.contains(l));
    if unknown {
        let problem = "a menu link or the announcement names a language the site does not have; use one of languages";
        return Some(("language", problem));
    }
    None
}

/// The refusal of `key` in `table`, at its line of `text`.
fn in_table(path: &Path, text: &str, table: &str, key: &str, problem: &str) -> ConfigError {
    ConfigError::Field {
        path: path.to_path_buf(),
        line: line_of_key_in(text, table, key),
        field: key.to_owned(),
        problem: problem.to_owned(),
    }
}

/// The first mistake in the tables whose checks span the file: `[alerts]`
/// against how the site sends `mail`, `[visitor_log]` and `[privacy]`
/// against the mode, and `[ai]` and `[limits]` on their own.
fn tables_mistake(
    file: &SiteFile,
    mail: Option<&MailSettings>,
    path: &Path,
    text: &str,
) -> Result<(), ConfigError> {
    if let Some((key, problem)) = file.alerts.mistake(mail) {
        return Err(in_table(path, text, "[alerts", key, problem));
    }
    if let Some((key, problem)) = file.visitor_log.mistake(file.mode) {
        return Err(in_table(path, text, "[visitor_log", key, problem));
    }
    if let Some((key, problem)) = file.limits.mistake() {
        return Err(in_table(path, text, "[limits", key, problem));
    }
    if let Some((key, problem)) = file.ai.mistake() {
        return Err(in_table(path, text, "[ai", key, problem));
    }
    if let Some((key, problem)) = file.privacy.mistake(file.mode) {
        return Err(in_table(path, text, "[privacy", key, problem));
    }
    Ok(())
}

impl Config {
    /// The settings file's name inside a site folder.
    pub const FILE_NAME: &str = "site.toml";

    /// Reads `site.toml` from the `site` folder and applies `env` on top.
    ///
    /// # Errors
    ///
    /// Returns [`ConfigError::Read`] when the file cannot be read, and the
    /// errors of [`Config::from_toml`] when its content is wrong.
    pub fn load(site: &Path, env: &Environment) -> Result<Self, ConfigError> {
        let mut path = site.to_path_buf();
        path.push(Self::FILE_NAME);
        let text = fs::read_to_string(&path).map_err(|source| ConfigError::Read {
            path: path.clone(),
            source,
        })?;
        Self::from_toml(&path, &text, env)
    }

    /// Checks the text of a settings file, named `path` in messages, and
    /// applies `env` on top.
    ///
    /// # Errors
    ///
    /// Returns [`ConfigError::Parse`] or [`ConfigError::Field`] with the line
    /// and field of the first mistake, and [`ConfigError::Environment`] when an
    /// environment variable holds a value that is not allowed.
    pub fn from_toml(path: &Path, text: &str, env: &Environment) -> Result<Self, ConfigError> {
        let mut file: SiteFile = toml::from_str(text).map_err(|source| ConfigError::Parse {
            path: path.to_path_buf(),
            line: line_of(text, source.span().map_or(0, |span| span.start)),
            field: field_of(text, &source),
            source: Box::new(source),
        })?;
        let field = |field: &str, problem: &str| ConfigError::Field {
            path: path.to_path_buf(),
            line: line_of_key(text, field),
            field: field.to_owned(),
            problem: problem.to_owned(),
        };
        if let Some((key, problem)) = layout_mistake(&file) {
            return Err(field(key, problem));
        }
        let preview_link_lifetime =
            preview_lifetime(&file).map_err(|(key, problem)| field(key, problem))?;
        if let Some(s3) = &file.media.s3 {
            if let Some((key, problem)) = s3.mistake() {
                return Err(field(key, problem));
            }
            if env.s3_keys().is_none() {
                let missing = "a bucket needs KHALID_S3_ACCESS_KEY_ID and KHALID_S3_SECRET_ACCESS_KEY set in the environment";
                return Err(field("bucket", missing));
            }
        }
        if file.trash_days > MOST_TRASH_DAYS {
            let most = "the trash keeps a deleted post for up to 3650 days, so use 1 to 3650, or 0 to never empty it";
            return Err(field("trash_days", most));
        }
        let mail = file.mail.take().map(|table| table.check(env)).transpose();
        let mail = mail.map_err(|(key, problem)| in_table(path, text, "[mail", key, problem))?;
        tables_mistake(&file, mail.as_ref(), path, text)?;
        let address = match env.get(Environment::ADDRESS) {
            Some(text) => AbsoluteUrl::parse(text).map_err(|source| ConfigError::Environment {
                variable: Environment::ADDRESS.to_owned(),
                source,
            })?,
            None => file.address,
        };
        let search_console = file
            .search_console
            .map(|table| table.check(&address, mail.as_ref()));
        let search_console = search_console
            .transpose()
            .map_err(|(key, problem)| in_table(path, text, "[search_console", key, problem))?;
        Ok(Self {
            name: file.name,
            address,
            mount: file.mount,
            admin_folder: file.admin_folder,
            mode: file.mode,
            slugs: file.slugs,
            default_language: file.default_language,
            languages: file.languages,
            seo: file.seo,
            reader: file.reader,
            reader_written: ReaderSwitch::written_in(text),
            template: file.template,
            nav: file.nav,
            announcement: file.announcement,
            media: file.media,
            mail,
            alerts: file.alerts,
            code: file.code,
            privacy: file.privacy,
            search_console,
            visitor_log: file.visitor_log,
            limits: file.limits,
            comments: file.comments,
            log: file.log,
            preview_link_lifetime,
            trash_days: (file.trash_days > 0).then_some(file.trash_days),
            ai: file.ai,
            ghost_content_api: file.ghost_content_api,
            remove_hidden_characters: file.remove_hidden_characters.unwrap_or(true),
        })
    }

    /// When alerts are raised and who gets them by email, from `[alerts]`.
    pub fn alerts(&self) -> &AlertSettings {
        &self.alerts
    }

    /// The site's own code for every page, from `[code]`; empty when the
    /// site has none.
    pub fn code(&self) -> &SiteCode {
        &self.code
    }

    /// How readers are asked for consent, from `[privacy]`.
    pub fn privacy(&self) -> &PrivacySettings {
        &self.privacy
    }

    /// How the site sends email, from `[mail]`, or `None` when it sends
    /// none.
    pub fn mail(&self) -> Option<&MailSettings> {
        self.mail.as_ref()
    }

    /// The Search Console connection, from `[search_console]`, or `None`
    /// when the owner has not opted in.
    pub fn search_console(&self) -> Option<&SearchConsoleSettings> {
        self.search_console.as_ref()
    }

    /// Who writes the editor's suggestions, from `[ai]`; off unless the
    /// owner names a provider.
    pub fn ai(&self) -> &AiSettings {
        &self.ai
    }

    /// Where the media library keeps its files, from `[media]`.
    pub fn media(&self) -> &MediaSettings {
        &self.media
    }

    /// How long a new preview link works: 7 days unless `site.toml` sets
    /// `preview_link_days` or `preview_link_hours`, from 1 hour to 30 days.
    pub fn preview_link_lifetime(&self) -> Duration {
        self.preview_link_lifetime
    }

    /// How many days a deleted post waits in the trash before `khalid
    /// serve` empties it: 30 unless `site.toml` sets `trash_days`, up to
    /// 3650, or `None` when it sets 0 and the trash is never emptied.
    pub fn trash_days(&self) -> Option<u16> {
        self.trash_days
    }

    /// Whether each visit is logged and for how long, from `[visitor_log]`;
    /// off unless the site switches it on.
    pub fn visitor_log(&self) -> &VisitorLogSettings {
        &self.visitor_log
    }

    /// Whether readers may comment on posts that do not say otherwise,
    /// from `[comments]`; open unless the site says closed or off.
    pub fn comments(&self) -> CommentSettings {
        self.comments
    }

    /// How many requests the APIs and the search page take a minute,
    /// from `[limits]`; the usual numbers unless the site sets its own.
    pub fn limits(&self) -> &LimitSettings {
        &self.limits
    }

    /// How much `khalid serve` logs and in which shape, from `[log]`;
    /// plain lines at `info` unless set.
    pub fn log(&self) -> LogSettings {
        self.log
    }

    /// Whether a copy of Ghost's Content API answers under
    /// `/ghost/api/content/`, from `ghost_content_api`; off unless the site
    /// switches it on, so front ends built for Ghost move by changing only
    /// their address and key (`docs/ghost-api.md`).
    pub fn ghost_content_api(&self) -> bool {
        self.ghost_content_api
    }

    /// Whether saved and published text loses hidden characters such as
    /// zero-width spaces; on by default (`docs/hidden-characters.md`).
    pub fn remove_hidden_characters(&self) -> bool {
        self.remove_hidden_characters
    }

    /// The site's name, shown in titles and feeds.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Where the site lives, such as `https://www.example.com/`.
    pub fn address(&self) -> &AbsoluteUrl {
        &self.address
    }

    /// The folder the blog sits under on that site, such as `/blog/`.
    pub fn mount(&self) -> &str {
        &self.mount
    }

    /// The folder under the mount where the admin answers, from
    /// `admin_folder`; `admin` unless the file says otherwise.
    pub fn admin_folder(&self) -> &AdminFolder {
        &self.admin_folder
    }

    /// Server, static or headless.
    pub fn mode(&self) -> Mode {
        self.mode
    }

    /// How slugs are written.
    pub fn slugs(&self) -> SlugMode {
        self.slugs
    }

    /// The language a page is in when nothing says otherwise.
    pub fn default_language(&self) -> &Locale {
        &self.default_language
    }

    /// Every language the site publishes in, in the order written.
    pub fn languages(&self) -> &[Locale] {
        &self.languages
    }

    /// The SEO settings, from `[seo]`.
    pub fn seo(&self) -> &SeoSettings {
        &self.seo
    }

    /// The AI info page's settings, from `[seo.ai_page]`.
    pub fn ai_page(&self) -> &AiPageSettings {
        &self.seo.ai_page
    }

    /// Which reader features the default templates show, from `[reader]`.
    pub fn reader(&self) -> &Reader {
        &self.reader
    }

    /// The look the site chose and its options, from `[template]`, as
    /// written. `khalid-theme` checks them against the look.
    pub fn template(&self) -> &TemplateChoice {
        &self.template
    }

    /// These settings with the look's defaults for the reader switches
    /// that `[reader]` leaves out. A key the site writes always wins.
    #[must_use]
    pub fn with_reader_defaults(mut self, defaults: &[(ReaderSwitch, bool)]) -> Self {
        for &(switch, on) in defaults {
            if !self.reader_written.contains(&switch) {
                *switch.field(&mut self.reader) = on;
            }
        }
        self
    }

    /// The header and footer menus, from `[nav]`.
    pub fn nav(&self) -> &NavSettings {
        &self.nav
    }

    /// The line shown above every page's header, from `[announcement]`, or
    /// `None` when the site has none.
    pub fn announcement(&self) -> Option<&Announcement> {
        self.announcement.as_ref()
    }
}

/// Why the settings could not be read.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum ConfigError {
    /// The settings file could not be read.
    #[error("could not read {}", path.display())]
    Read {
        /// The file.
        path: PathBuf,
        /// What the file system reported.
        #[source]
        source: io::Error,
    },
    /// The file is not valid, or a field has the wrong kind of value.
    #[error("{}, line {line}, field {field:?}: {}", path.display(), source.message())]
    Parse {
        /// The file.
        path: PathBuf,
        /// The 1-based line of the mistake.
        line: usize,
        /// The field, or empty when the mistake is not in one field.
        field: String,
        /// What the TOML reader found.
        #[source]
        source: Box<toml::de::Error>,
    },
    /// A field is readable but breaks a rule that spans the file.
    #[error("{}, line {line}, field {field:?}: {problem}", path.display())]
    Field {
        /// The file.
        path: PathBuf,
        /// The 1-based line of the field.
        line: usize,
        /// The field.
        field: String,
        /// The rule it breaks.
        problem: String,
    },
    /// An environment variable holds a value that is not allowed.
    #[error("the environment variable {variable} is not a valid address")]
    Environment {
        /// The variable.
        variable: String,
        /// Why its value was refused.
        #[source]
        source: ParseUrlError,
    },
}
