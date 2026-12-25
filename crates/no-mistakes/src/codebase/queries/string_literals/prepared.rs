use super::{StringLiteralRow, StringLiteralsArgs, StringLiteralsReport};
use crate::codebase::dependencies::graph::TsFactLookup;
use crate::codebase::queries::diagnostics::QueryDiagnostics;
use crate::codebase::queries::file_facts::{for_each_file, named_files};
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
            args.prefixes.iter().all(|prefix| !prefix.is_empty()),
            "prefixes must not contain an empty string"
        );
        let pattern = args.pattern.as_deref().map(whole_value).transpose()?;
        let (root, files) = named_files(&args.files, args.root.as_deref(), cwd)?;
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
        let mut literals = Vec::new();
        let incomplete = for_each_file(
            &self.root,
            &self.files,
            facts,
            "String literals",
            |file, facts| {
                let Some(found) = &facts.string_literals else {
                    return false;
                };
                literals.extend(
                    found
                        .iter()
                        .filter(|literal| self.keeps(&literal.value))
                        .map(|literal| StringLiteralRow {
                            file: file.to_string(),
                            line: literal.line,
                            value: literal.value.clone(),
                        }),
                );
                true
            },
        );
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
