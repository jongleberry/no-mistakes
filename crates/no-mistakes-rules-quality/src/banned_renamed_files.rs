use anyhow::Result;
use matching::{compile_basenames, matches, CompiledBasename};
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rule_kernel::paths::relative_slash_path;
use rayon::prelude::*;
use serde::Deserialize;
use std::path::{Path, PathBuf};

pub mod matching;

pub const RULE_ID: &str = "banned-renamed-files";

#[derive(Deserialize, Default, Clone)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
pub(crate) struct BannedBasename {
    pub(crate) name: String,
    pub(crate) extensions: Option<Vec<String>>,
    pub(crate) scope: Option<String>,
    pub(crate) message: String,
    /// Match `<name>` followed by one or more extension segments (e.g.
    /// `webpack.config.prod.js`), with the final extension in `extensions`.
    /// Without any list, any final extension matches, and so does `<name>`.
    pub(crate) match_compound_extensions: bool,
    /// Regex matched against the file basename. Authoritative when set: the
    /// `extensions` filter is not applied to entries with a `pattern`.
    pub(crate) pattern: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct Options {
    pub(crate) scope: Option<String>,
    pub(crate) banned_basenames: Vec<BannedBasename>,
    pub(crate) extensions: Option<Vec<String>>,
}

pub fn scan(root: &Path, opts: &Options, files: &[PathBuf]) -> Result<Vec<RuleFinding>> {
    let compiled = compile_basenames(opts)?;
    let mut findings: Vec<RuleFinding> = files
        .par_iter()
        .flat_map(|path| check_file(path, root, opts, &compiled))
        .collect();
    no_mistakes_rule_kernel::finding::sort_by_file(&mut findings);
    Ok(findings)
}

fn check_file(
    path: &Path,
    root: &Path,
    opts: &Options,
    compiled: &[CompiledBasename],
) -> Vec<RuleFinding> {
    let rel = relative_slash_path(root, path);

    let Some(file_name) = path.file_name().and_then(|n| n.to_str()) else {
        return Vec::new();
    };

    let mut findings = compiled
        .iter()
        .filter(|banned| {
            banned
                .def
                .scope
                .as_deref()
                .or(opts.scope.as_deref())
                .is_none_or(|scope| {
                    let scope = normalize_scope(scope);
                    scope.is_empty() || rel == scope || rel.starts_with(&format!("{scope}/"))
                })
        })
        .filter(|banned| {
            matches(
                file_name,
                banned,
                banned
                    .def
                    .extensions
                    .as_deref()
                    .or(opts.extensions.as_deref()),
            )
        })
        .map(|banned| RuleFinding {
            causes: Vec::new(),
            uncovered_lines: Vec::new(),
            rule: RULE_ID.to_string(),
            file: rel.clone(),
            line: 1,
            message: banned.def.message.clone(),
            import: None,
            // An entry with a `pattern` can leave its name out.
            target: Some(match banned.def.name.as_str() {
                "" => banned.def.pattern.clone().unwrap_or_default(),
                name => name.to_string(),
            }),
        })
        .collect();
    no_mistakes_rule_kernel::finding::join_targets(&mut findings);
    findings
}

fn normalize_scope(scope: &str) -> &str {
    let scope = scope.trim().trim_end_matches('/');
    if scope == "." {
        ""
    } else {
        scope.strip_prefix("./").unwrap_or(scope)
    }
}

#[cfg(test)]
mod tests;
