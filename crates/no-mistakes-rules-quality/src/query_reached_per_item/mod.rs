//! Per-item effect analysis over borrowed language sources.
use no_mistakes_rule_kernel::{allow_usage::AllowUsage, file_diagnostics::Unanalyzable};
use serde::Deserialize;

pub mod accounting;
pub mod empty_roots;
mod regions;
pub use regions::project_go_directory;
mod resolve;
pub mod traces;
pub use resolve::project;

pub const RULE_ID: &str = "query-reached-per-item";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Allowance {
    pub file: String,
    pub function: Option<String>,
    pub callee: Option<String>,
    pub line: Option<u32>,
}

pub struct Sink {
    pub kind: String,
    pub module: String,
    pub export: String,
}

pub struct Ctx<'a> {
    pub sinks: &'a [Sink],
    pub message: &'a str,
    pub rule_message: Option<&'a str>,
    pub unanalyzable: Unanalyzable,
    pub allow: &'a [Allowance],
    pub usage: Option<&'a AllowUsage>,
}

pub const LANGUAGES: &[(&str, &[&str])] = &[
    ("python", &["py"]),
    ("go", &["go"]),
    ("rust", &["rs"]),
    ("rails", &["rb"]),
    ("php", &["php"]),
    ("java", &["java"]),
    ("kotlin", &["kt"]),
    ("elixir", &["ex", "exs"]),
    ("dart", &["dart"]),
    ("swift", &["swift"]),
    ("dotnet", &["cs"]),
];

pub fn known(language: &str) -> bool {
    LANGUAGES.iter().any(|(id, _)| *id == language)
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct Options {
    pub effects: Vec<String>,
    pub allow: Vec<Allowance>,
    pub exempt_capped_cursor_page_reads: bool,
    pub languages: Vec<String>,
}

#[cfg(test)]
mod tests;
