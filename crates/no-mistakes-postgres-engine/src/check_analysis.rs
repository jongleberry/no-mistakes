use crate::SqlObligationVerdict;
use crate::SqlVerdictStatus;
use no_mistakes_invocation::RepoPath;
use no_mistakes_ts_analysis::ts_resolver::normalize_path;
use no_mistakes_ts_facts::extract::{ExportedBinding, ImportedBinding};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

pub fn sort_verdicts(verdicts: &mut [SqlObligationVerdict]) {
    verdicts.sort_by(|left, right| {
        (
            &left.profile,
            &left.rule,
            &left.application,
            &left.file,
            left.span,
            &left.subcheck,
            left.status,
            left.advisory,
            left.evidence,
            &left.known_prefix,
            &left.helper_lines,
            &left.residual_reasons,
        )
            .cmp(&(
                &right.profile,
                &right.rule,
                &right.application,
                &right.file,
                right.span,
                &right.subcheck,
                right.status,
                right.advisory,
                right.evidence,
                &right.known_prefix,
                &right.helper_lines,
                &right.residual_reasons,
            ))
    });
}

/// Resolve `verdict.file` against `root` by file identity: prefer the exact
/// host-native path when prepared facts exist for it (preserving literal `\`
/// characters in POSIX filenames), and fall back to portable `RepoPath`
/// normalization only when no prepared file exists at the native path.
pub fn resolve_verdict_path(root: &Path, file: &str, has_file: impl Fn(&Path) -> bool) -> PathBuf {
    let native = normalize_path(&RepoPath::resolve_native_path(root, Path::new(file)));
    if has_file(&native) {
        return native;
    }
    let portable = normalize_path(&RepoPath::resolve_os_path(root, file));
    if portable != native && has_file(&portable) {
        portable
    } else {
        native
    }
}

pub mod locate;

type FailedSqlSources = std::collections::BTreeSet<PathBuf>;

pub struct Bindings<'a> {
    pub exported_bindings: &'a [ExportedBinding],
    pub imported_bindings: &'a [ImportedBinding],
    pub star_reexport_specifiers: &'a [String],
}

/// Borrow only the module facts that the request has already prepared.
pub trait BindingSource {
    fn bindings(&self, path: &Path) -> Option<Bindings<'_>>;
    fn source_failed(&self, path: &Path) -> bool;
    fn note_resolution(&self);
}

pub fn skipped_statements(verdicts: &[SqlObligationVerdict]) -> BTreeMap<String, usize> {
    let mut counts = BTreeMap::new();
    let sites: BTreeSet<_> = verdicts
        .iter()
        .filter(|verdict| {
            verdict.status == SqlVerdictStatus::Abstain
                && match verdict.rule.as_str() {
                    "postgres-no-offset" => true,
                    "postgres-explicit-columns" | "postgres-sql-shape-policy" => {
                        verdict.residual_reasons.iter().any(|reason| {
                            matches!(
                                crate::SqlResidualReason::parse_code(reason),
                                Some(
                                    crate::SqlResidualReason::UnresolvedSqlFragment
                                        | crate::SqlResidualReason::MissingPreparedSqlFacts
                                        | crate::SqlResidualReason::InvalidSql
                                        | crate::SqlResidualReason::SqlVariantsTruncated
                                        | crate::SqlResidualReason::OpaqueSqlTail
                                )
                            )
                        })
                    }
                    _ => false,
                }
        })
        .map(|verdict| (verdict.rule.as_str(), verdict.file.as_str(), verdict.span))
        .collect();
    for (rule, _, _) in sites {
        *counts.entry(rule.to_owned()).or_insert(0) += 1;
    }
    counts
}

#[cfg(test)]
mod tests;
