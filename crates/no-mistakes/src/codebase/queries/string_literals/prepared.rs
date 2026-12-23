use super::{StringLiteralRow, StringLiteralsArgs, StringLiteralsReport};
use crate::codebase::dependencies::extract::is_indexable;
use crate::codebase::dependencies::graph::TsFactLookup;
use crate::codebase::import_usages::paths::normalize_input_path;
use crate::codebase::queries::diagnostics::QueryDiagnostics;
use crate::codebase::ts_source::relative_slash_path;
use anyhow::{anyhow, ensure, Result};
use regex::Regex;
use std::path::{Path, PathBuf};

/// The validated inputs of one request.
pub struct PreparedStringLiterals {
    root: PathBuf,
    files: Vec<PathBuf>,
    prefixes: Vec<String>,
    pattern: Option<Regex>,
}

impl PreparedStringLiterals {
    pub fn new(args: &StringLiteralsArgs, cwd: &Path) -> Result<Self> {
        ensure!(
            !args.files.is_empty(),
            "files must contain at least one path"
        );
        ensure!(
            args.files.iter().all(|file| !file.as_os_str().is_empty()),
            "files must not contain an empty path"
        );
        ensure!(
            args.prefixes.iter().all(|prefix| !prefix.is_empty()),
            "prefixes must not contain an empty string"
        );
        let pattern = args.pattern.as_deref().map(whole_value).transpose()?;
        // Absolute, so that rows stay root-relative under `--root .` too.
        let root = args.root.as_deref().unwrap_or(cwd);
        let root = crate::codebase::ts_resolver::normalize_path(&crate::config::resolve(cwd, root));
        let mut files: Vec<_> = args
            .files
            .iter()
            .map(|file| normalize_input_path(file, &root, cwd))
            .collect();
        files.sort();
        files.dedup();
        Ok(Self {
            root,
            files,
            prefixes: args.prefixes.clone(),
            pattern,
        })
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn files(&self) -> &[PathBuf] {
        &self.files
    }

    pub(super) fn report(&self, facts: &dyn TsFactLookup) -> StringLiteralsReport {
        let mut files: Vec<_> = self
            .files
            .iter()
            .map(|path| (relative_slash_path(&self.root, path), path))
            .collect();
        files.sort();
        let mut literals = Vec::new();
        let mut incomplete = Vec::new();
        for (file, path) in files {
            if !is_indexable(path) {
                let message = "Only TS and JS source files are read".to_string();
                incomplete.push((file, "unsupported-file", message));
                continue;
            }
            let Some(facts) = facts.get_ts_facts(path) else {
                let message = "Prepared source facts are unavailable".to_string();
                incomplete.push((file, "missing-facts", message));
                continue;
            };
            // A recovered parse still reports what it found, beside the reason.
            if let Some(error) = &facts.operational_error {
                incomplete.push((file.clone(), "operational-error", error.clone()));
            } else if let Some(error) = &facts.parse_error {
                incomplete.push((file.clone(), "parse-error", error.clone()));
            }
            let Some(found) = &facts.string_literals else {
                if facts.operational_error.is_none() {
                    let message = "String literals were not collected".to_string();
                    incomplete.push((file, "missing-facts", message));
                }
                continue;
            };
            literals.extend(
                found
                    .iter()
                    .filter(|literal| self.keeps(&literal.value))
                    .map(|literal| StringLiteralRow {
                        file: file.clone(),
                        line: literal.line,
                        value: literal.value.clone(),
                    }),
            );
        }
        StringLiteralsReport {
            literals,
            diagnostics: QueryDiagnostics::from_entries(incomplete),
        }
    }

    /// Every given filter must accept the value; any one prefix is enough.
    fn keeps(&self, value: &str) -> bool {
        let prefixed = self.prefixes.is_empty()
            || self
                .prefixes
                .iter()
                .any(|prefix| value.starts_with(prefix.as_str()));
        prefixed
            && self
                .pattern
                .as_ref()
                .is_none_or(|pattern| pattern.is_match(value))
    }
}

/// The `keyPattern` contract: a nonempty Rust regular expression over the entire value.
/// The pattern must also compile alone, so it cannot close the anchoring group.
fn whole_value(pattern: &str) -> Result<Regex> {
    Regex::new(pattern)
        .and_then(|_| Regex::new(&format!(r"\A(?:{pattern})\z")))
        .ok()
        .filter(|_| !pattern.trim().is_empty())
        .ok_or_else(|| {
            anyhow!("invalid pattern `{pattern}`: expected a nonempty Rust regular expression")
        })
}
