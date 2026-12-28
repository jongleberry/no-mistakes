use anyhow::{Context, Result};
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rule_kernel::paths::relative_slash_path;
use no_mistakes_rule_kernel::source_access::{read_language_source, RuleSources};
use regex::Regex;
use serde::Deserialize;
use std::cell::Cell;
use std::collections::HashSet;
use std::path::Path;

thread_local! {
    pub static PREFILTER_SKIPS: Cell<u32> = const { Cell::new(0) };
}

mod domain;
mod encoding;
mod scan;
use domain::{banned_domain_needles, email_domain, message, normalize_domain};
pub use scan::{check_file_with_sources, scan_email_lines, AuditSink};

pub use no_mistakes_testing_engine::ids::TEST_EMAIL_DOMAIN_POLICY as RULE_ID;

const DEFAULT_EXTENSIONS: &[&str] = &[
    ".cjs", ".css", ".csv", ".cts", ".html", ".js", ".jsx", ".json", ".jsonc", ".md", ".mjs",
    ".mts", ".sql", ".ts", ".tsx", ".txt", ".xml", ".yml", ".yaml",
];

const EMAIL_PATTERN: &str = r"(?i)[a-z0-9._%+\$\{\}-]+@[a-z0-9.-]+\.[a-z]{2,}|[a-z0-9._%+\$\{\}-]+%40[a-z0-9.-]*(?:\.|%2e)[a-z0-9.%+-]+";

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Options {
    pub banned_domains: Option<Vec<String>>,
    #[serde(default)]
    pub allowed_email_patterns: Vec<String>,
    #[serde(default)]
    pub replacement: Option<String>,
    #[serde(default)]
    pub extensions: Vec<String>,
}

pub struct CompiledOptions {
    pub(super) email: Regex,
    pub(super) banned_domains: HashSet<String>,
    pub(super) domain_needles: Vec<Box<[u8]>>,
    pub(super) allowed: Vec<Regex>,
    pub extensions: Vec<String>,
    pub(super) replacement: Option<String>,
}

impl Options {
    pub fn validate(&self) -> Result<()> {
        anyhow::ensure!(
            self.banned_domains.is_some(),
            "{RULE_ID}: bannedDomains is required; list the domains to ban, or `[]` for none"
        );
        compile_options(self).map(drop)
    }
}

pub fn compile_options(opts: &Options) -> Result<CompiledOptions> {
    let extensions = if opts.extensions.is_empty() {
        DEFAULT_EXTENSIONS
            .iter()
            .map(|ext| (*ext).to_string())
            .collect()
    } else {
        opts.extensions.clone()
    };
    let banned_domains: HashSet<String> = opts
        .banned_domains
        .iter()
        .flatten()
        .map(|domain| normalize_domain(domain))
        .collect();
    let domain_needles = banned_domain_needles(&banned_domains);
    Ok(CompiledOptions {
        email: Regex::new(EMAIL_PATTERN).expect("email regex is valid"),
        banned_domains,
        domain_needles,
        allowed: opts
            .allowed_email_patterns
            .iter()
            .map(|pattern| {
                Regex::new(pattern).with_context(|| {
                    format!("{RULE_ID} contains invalid allowed pattern `{pattern}`")
                })
            })
            .collect::<Result<Vec<_>>>()?,
        extensions,
        replacement: opts.replacement.clone(),
    })
}

#[cfg(test)]
mod tests;
