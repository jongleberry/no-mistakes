//! One walk from an export to the file that defines it.
//!
//! The search returns that file, or the file that has no facts where the
//! specifier still resolved. Callers read a queue, a stable string, or an
//! unread file from the result. `export *` does not re-export `default`, and
//! two star exports of one name count only when they agree.

use crate::extract::FileFacts;
use crate::PathRemapper;
use no_mistakes_ts_analysis::ts_resolver::ImportResolverFacade;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// The file and local binding an export names, with its canonical export.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct ExportOrigin {
    pub file: PathBuf,
    pub binding: String,
    pub export: String,
}

/// Where following an export stopped.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum ExportEnd {
    Origin(ExportOrigin),
    /// The specifier resolved to a file this analysis did not read.
    NoFacts {
        file: PathBuf,
    },
}

/// The end of a search, plus every export name the walk saw.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct FollowedExport {
    pub end: Option<ExportEnd>,
    pub origin_requested: Option<String>,
    pub via_bound_default: bool,
    pub seen: Vec<String>,
    pub unread: Vec<PathBuf>,
}

/// `Stable` is an enqueue string: a blocked export stops the walk, and an
/// explicit export with no value does not continue into `export *`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FollowKind {
    Value,
    Stable,
    JobName,
}

pub fn follow_export<R: ImportResolverFacade>(
    facts: &HashMap<PathBuf, FileFacts>,
    resolver: &R,
    remapper: &dyn PathRemapper,
    path: &Path,
    export: &str,
    kind: FollowKind,
) -> FollowedExport {
    follow_export_candidates(facts, resolver, remapper, path, export, kind).followed
}

pub(crate) use walk::{follow_export_candidates, package_exports};

#[path = "export_origin_decide.rs"]
mod decide;
pub(crate) use decide::imported_binding;
#[path = "export_origin_walk.rs"]
mod walk;

#[cfg(test)]
#[path = "export_origin_tests.rs"]
mod tests;
