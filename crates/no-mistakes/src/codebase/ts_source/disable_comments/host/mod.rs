//! The directives in one file's real comments, read with the syntax of its language.
//! Suppression and the directive audit share this list, so they cannot disagree
//! about what a comment is.
use super::{named_rule, DisableDirective, NamedDisableDirective};
use std::ops::Range;
use std::path::Path;

mod javascript;
mod judge;
pub(super) mod markdown;
mod named;
mod rust;
mod sql;
mod tokens;
mod tree;
mod yaml;
#[doc(hidden)]
pub use javascript::{comment_directives, directives as javascript_directives};
use judge::judge;

/// Why a directive in a real comment cannot suppress anything.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Misplacement {
    RustDocumentation,
    AfterCode,
    NextLineAfterCode,
    BlockComment,
    MissingSpace,
    /// Not the first name of a comma-separated list, which only ESLint reads.
    Listed,
}

impl Misplacement {
    /// Completes "directive for `rule` ...".
    pub(crate) fn detail(self) -> &'static str {
        match self {
            Self::RustDocumentation => {
                "in a Rust documentation comment cannot suppress findings; use a plain `//` comment instead"
            }
            Self::AfterCode => {
                "cannot disable the file after its content has started; `no-mistakes-disable-file` must come before the first statement"
            }
            Self::NextLineAfterCode => {
                "shares its line with code, so it cannot apply to the next line; put it on its own line above the finding, or use `no-mistakes-disable-line`"
            }
            Self::BlockComment => {
                "in a block comment cannot suppress findings here; use a line comment instead"
            }
            Self::MissingSpace => "needs a space after `--` to suppress findings",
            Self::Listed => {
                "in a comma-separated list cannot suppress findings; give each rule its own comment"
            }
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
#[doc(hidden)]
pub struct HostDirective {
    pub(crate) rule: Box<str>,
    pub(crate) reason: Option<Box<str>>,
    pub(crate) directive: DisableDirective,
    pub(crate) misplaced: Option<Misplacement>,
    /// Text such as a heredoc can hold a directive that works, but it may also be
    /// data, so the audit does not judge it.
    pub(crate) audited: bool,
}

impl HostDirective {
    pub(crate) fn named(&self) -> NamedDisableDirective {
        NamedDisableDirective {
            rule: self.rule.to_string(),
            directive: self.directive,
        }
    }
}

/// Where a language keeps text that can hold a directive.
enum Region {
    Comment(Range<usize>),
    /// Text of another language, such as a heredoc or a YAML block scalar. It keeps
    /// the line scanner, which knows no grammar and starts afresh in each region.
    /// `quotes` is off for prose, where an apostrophe is not a string.
    Text {
        range: Range<usize>,
        audited: bool,
        quotes: bool,
    },
}

/// How the list relates to the line scanner that serves every other file type.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum HostRole {
    /// The list decides which same-line directives suppress.
    Decides,
    /// Markdown also accepts `//`, `#` and `--` in prose, which are not comments there.
    Adds,
    /// Only the audit reads it. MDX keeps JavaScript quote tracking for suppression.
    AuditOnly,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Language {
    Javascript,
    Markdown,
    Mdx,
    Rust,
    Ruby,
    Bash,
    CSharp,
    Swift,
    Python,
    Toml,
    Sql,
    Yaml,
}

fn language(path: &Path) -> Option<Language> {
    let extension = path.extension()?.to_str()?.to_ascii_lowercase();
    Some(match extension.as_str() {
        "md" | "markdown" => Language::Markdown,
        "mdx" => Language::Mdx,
        "rs" => Language::Rust,
        "rb" => Language::Ruby,
        "sh" | "bash" => Language::Bash,
        "cs" => Language::CSharp,
        "swift" => Language::Swift,
        "py" | "pyi" => Language::Python,
        "toml" => Language::Toml,
        "sql" => Language::Sql,
        "yml" | "yaml" => Language::Yaml,
        _ if no_mistakes_ts_facts::extract::is_indexable(path) => Language::Javascript,
        _ => return None,
    })
}

pub(crate) fn host_role(path: &Path) -> Option<HostRole> {
    Some(match language(path)? {
        Language::Markdown => HostRole::Adds,
        Language::Mdx => HostRole::AuditOnly,
        _ => HostRole::Decides,
    })
}

/// Reads every language except JavaScript, whose comments come from the shared
/// parse. `None` means that no grammar covers the file or that it does not parse;
/// callers then keep the line scanner.
pub(crate) fn host_directives(source: &str, path: &Path) -> Option<Vec<HostDirective>> {
    let regions = match language(path)? {
        Language::Javascript => return None,
        Language::Rust => return Some(rust::directives(source)),
        Language::Markdown | Language::Mdx => markdown::regions(source),
        Language::Ruby => tree::regions(source, &tree_sitter_ruby::LANGUAGE.into())?,
        Language::Bash => tree::regions(source, &tree_sitter_bash::LANGUAGE.into())?,
        Language::CSharp => tree::regions(source, &tree_sitter_c_sharp::LANGUAGE.into())?,
        Language::Swift => tree::regions(source, &tree_sitter_swift::LANGUAGE.into())?,
        Language::Python => tokens::python(source)?,
        Language::Toml => tokens::toml(source),
        Language::Sql => sql::regions(source)?,
        Language::Yaml => yaml::regions(source)?,
    };
    Some(judge(source, regions, false))
}

/// The directive that suppresses `rule` at `line`, or in the whole file.
#[doc(hidden)]
pub fn covering<'a>(
    directives: &'a [HostDirective],
    rule: &str,
    line: Option<u32>,
) -> Option<&'a HostDirective> {
    let whole_file = |item: &&HostDirective| {
        item.misplaced.is_none()
            && *item.rule == *rule
            && matches!(item.directive, DisableDirective::File { .. })
    };
    directives
        .iter()
        .find(whole_file)
        .or_else(|| matching(directives, rule, line?))
}

/// The same-line or next-line directive that covers `line`.
pub(crate) fn matching<'a>(
    directives: &'a [HostDirective],
    rule: &str,
    line: u32,
) -> Option<&'a HostDirective> {
    directives.iter().find(|item| {
        item.misplaced.is_none()
            && *item.rule == *rule
            && match item.directive {
                DisableDirective::Line { line: own } => own == line,
                DisableDirective::NextLine { line: own } => own + 1 == line,
                DisableDirective::File { .. } => false,
            }
    })
}
