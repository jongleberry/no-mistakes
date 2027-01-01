use super::ignored::IgnoredBy;
use crate::codebase::queries::render::Report;
use serde::Serialize;
use std::io::{self, Write};
use std::path::PathBuf;
use std::process::ExitCode;

#[derive(Serialize, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub(super) enum Status {
    Resolved,
    Unresolved,
    External,
    /// A missing URL target or a type import with an unknown compiler version.
    Unknown,
    /// An exported local alias may require code or disappear during emit.
    #[serde(rename = "unknown")]
    UnknownAlias,
    /// The target is a file that Git ignores.
    Ignored,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub(super) struct ImportRow {
    pub(super) specifier: String,
    pub(super) kind: &'static str,
    pub(super) status: Status,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) resolved: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) compiler_target: Option<Option<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) runtime_target: Option<String>,
    pub(super) computed: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) ignored_by: Option<IgnoredBy>,
    /// For an unresolved row, the files that Git might be hiding.
    #[serde(skip)]
    pub(super) candidates: Vec<PathBuf>,
}

/// Structured warning emitted when ambient module discovery could not fully
/// inspect part of a tsconfig's scope.
#[derive(Serialize, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "camelCase")]
pub struct ResolveCheckWarning {
    #[serde(rename = "type")]
    pub kind: &'static str,
    pub file: String,
    pub message: String,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct ResolveCheckReport {
    pub(super) file: String,
    pub(super) all_resolve: bool,
    pub(super) imports: Vec<ImportRow>,
    /// Specifiers that should have resolved but did not.
    pub(super) unresolved: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(super) warnings: Vec<ResolveCheckWarning>,
}

impl ResolveCheckReport {
    pub(super) fn unknown_version_imports(&self) -> impl Iterator<Item = &ImportRow> {
        self.imports
            .iter()
            .filter(|row| matches!(row.kind, "type" | "require") && row.status == Status::Unknown)
    }

    pub(super) fn warn_versioned_imports(&self) {
        for row in self.unknown_version_imports() {
            eprintln!("warning: {}: The installed TypeScript version is unknown. typesVersions or types@ conditions for '{}' may select different declarations.", self.file, row.specifier);
        }
        for warning in &self.warnings {
            eprintln!("warning: {}: {}", self.file, warning.message);
        }
    }

    pub(super) fn exit_code(&self) -> ExitCode {
        if self.all_resolve {
            ExitCode::SUCCESS
        } else {
            ExitCode::FAILURE
        }
    }
}

impl Report for ResolveCheckReport {
    fn write_human(&self, w: &mut dyn Write) -> io::Result<()> {
        writeln!(w, "{}", self.file)?;
        for row in &self.imports {
            match (row.status, &row.resolved) {
                (Status::Resolved, Some(target)) => {
                    writeln!(w, "  ok       {} -> {}", row.specifier, target)?;
                }
                (Status::Unresolved, _) => writeln!(w, "  MISSING  {}", row.specifier)?,
                (Status::Unknown | Status::UnknownAlias, _) => {
                    writeln!(w, "  unknown  {}", row.specifier)?;
                }
                (Status::Ignored, _) => {
                    if let Some(by) = &row.ignored_by {
                        writeln!(
                            w,
                            "  ignored  {} -> {} ({}:{}: {})",
                            row.specifier, by.path, by.source, by.line, by.pattern
                        )?;
                    }
                }
                _ => writeln!(w, "  external {}", row.specifier)?,
            }
        }
        for warning in &self.warnings {
            writeln!(w, "  warning  {}", warning.message)?;
        }
        Ok(())
    }

    fn write_paths(&self, w: &mut dyn Write) -> io::Result<()> {
        self.warn_versioned_imports();
        for row in &self.imports {
            if let Some(target) = &row.resolved {
                writeln!(w, "{target}")?;
            }
        }
        Ok(())
    }
}
