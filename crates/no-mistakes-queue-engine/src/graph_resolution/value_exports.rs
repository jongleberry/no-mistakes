use crate::extract::FileFacts;
use crate::{follow_export, ExportEnd, FollowKind};
use no_mistakes_ts_analysis::ts_resolver::ImportResolverFacade;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Eq, PartialEq)]
pub(crate) struct ValueOrigin {
    pub file: PathBuf,
    pub export: String,
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub(crate) enum ValueOriginResolution {
    Resolved(ValueOrigin),
    Unresolved { seen_exports: Vec<String> },
}

pub(crate) fn resolve_value_origin<R: ImportResolverFacade>(
    facts: &HashMap<PathBuf, FileFacts>,
    resolver: &R,
    remapper: &dyn crate::PathRemapper,
    path: &Path,
    export: &str,
) -> ValueOriginResolution {
    let followed = follow_export(facts, resolver, remapper, path, export, FollowKind::Value);
    match followed.end {
        Some(ExportEnd::Origin(origin)) => ValueOriginResolution::Resolved(ValueOrigin {
            file: origin.file,
            export: origin.export,
        }),
        Some(ExportEnd::NoFacts { .. }) | None => ValueOriginResolution::Unresolved {
            seen_exports: followed.seen,
        },
    }
}

#[cfg(test)]
#[path = "value_exports_tests.rs"]
mod tests;
