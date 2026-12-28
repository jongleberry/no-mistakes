mod literals;
mod scan;

use anyhow::{bail, Result};
use no_mistakes_rule_kernel::allow_usage::AllowUsage;
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rule_kernel::path_filter::GlobMatcher;
use no_mistakes_rule_kernel::paths::relative_slash_path;
use no_mistakes_rule_kernel::source_access::{read_language_source, RuleSources};
use scan::scan_source_audited;
use serde::Deserialize;
use std::path::Path;

pub use no_mistakes_testing_engine::ids::TEST_FIXTURE_SIZE_CAP as RULE_ID;

const SCRIPT_EXTENSIONS: &[&str] = &[".cjs", ".cts", ".js", ".jsx", ".mjs", ".mts", ".ts", ".tsx"];

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct Options {
    pub threshold: Option<u64>,
    pub exemptions: Vec<u64>,
    pub each_calls: Vec<String>,
    pub each_table_mode: EachTableMode,
    pub scopes: Scopes,
}

#[derive(Clone, Copy, Default, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum EachTableMode {
    #[default]
    PerElement,
    AllElements,
}

#[derive(Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
pub struct Scopes {
    pub tests: Vec<String>,
    pub helpers: Vec<String>,
}

pub struct Compiled {
    pub threshold: Option<u64>,
    pub(super) exemptions: Vec<u64>,
    pub(super) each_calls: Vec<(String, String)>,
    pub(super) each_table_mode: EachTableMode,
    tests: GlobMatcher,
    helpers: GlobMatcher,
}

pub fn compile_options(opts: &Options) -> Result<Compiled> {
    let each_calls = opts
        .each_calls
        .iter()
        .map(|call| split_each_call(call))
        .collect::<Result<Vec<_>>>()?;
    Ok(Compiled {
        threshold: opts.threshold,
        exemptions: opts.exemptions.clone(),
        each_calls,
        each_table_mode: opts.each_table_mode,
        tests: GlobMatcher::new(&opts.scopes.tests, &format!("{RULE_ID} scopes.tests"))?,
        helpers: GlobMatcher::new(&opts.scopes.helpers, &format!("{RULE_ID} scopes.helpers"))?,
    })
}

impl Compiled {
    pub fn includes(&self, root: &Path, path: &Path) -> bool {
        let file = relative_file(root, path);
        is_script(&file) && in_scope(self, &file)
    }
}

fn split_each_call(call: &str) -> Result<(String, String)> {
    let Some((object, property)) = call.split_once('.') else {
        bail!("{RULE_ID} eachCalls entry `{call}` must be object.property");
    };
    if !is_ident(object) || !is_ident(property) {
        bail!("{RULE_ID} eachCalls entry `{call}` must be object.property");
    }
    Ok((object.to_string(), property.to_string()))
}

fn is_ident(value: &str) -> bool {
    let mut chars = value.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    (first == '_' || first == '$' || first.is_ascii_alphabetic())
        && chars.all(|character| {
            character == '_' || character == '$' || character.is_ascii_alphanumeric()
        })
}

pub(super) fn in_scope(policy: &Compiled, rel: &str) -> bool {
    policy.tests.is_match(rel) || policy.helpers.is_match(rel)
}

pub(super) fn is_script(rel: &str) -> bool {
    SCRIPT_EXTENSIONS.iter().any(|ext| rel.ends_with(ext))
}

pub(super) fn relative_file(root: &Path, path: &Path) -> String {
    relative_slash_path(root, path)
}

pub fn scan_file(
    root: &Path,
    path: &Path,
    policy: &Compiled,
    sources: &impl RuleSources,
) -> Vec<RuleFinding> {
    scan_file_audited(root, path, policy, sources, None).unwrap_or_default()
}

pub fn scan_file_audited(
    root: &Path,
    path: &Path,
    policy: &Compiled,
    sources: &impl RuleSources,
    usage: Option<&AllowUsage>,
) -> Option<Vec<RuleFinding>> {
    let rel = relative_file(root, path);
    if !is_script(&rel) || !in_scope(policy, &rel) {
        return Some(Vec::new());
    }
    let source = read_language_source(sources, path)?;
    scan_source_audited(&rel, &source, policy, usage)
}

pub fn scan_source(file: &str, source: &str, policy: &Compiled) -> Vec<RuleFinding> {
    scan_source_audited(file, source, policy, None).unwrap_or_default()
}

#[cfg(test)]
mod tests;
