use super::PreparedTestPlanRequest;
use no_mistakes_core::tests::config_invalidation::apply_unified_hunks;
use no_mistakes_core::tests::diff_parser::{DiffFile, DiffFileStatus};
use no_mistakes_core::tests::prepared_plan::{classify_sql_source, SqlSourceEvidence};
use std::path::Path;

impl PreparedTestPlanRequest {
    // Several runners can miss the same change in one impacted-checks request.
    pub fn unaccounted_sql_input(&self, file: &str) -> Option<&'static str> {
        let path = no_mistakes_core::config::resolve(&self.root, Path::new(file));
        if let Some(cached) = self
            .sql_inputs
            .lock()
            .expect("prepared sql-input cache mutex poisoned")
            .get(&path)
            .copied()
        {
            return cached;
        }
        // The checkout can represent either side of an explicit diff.
        let current = self.revisions.read_head_or_checkout(&path).into_source();
        let mut evidence = current
            .as_deref()
            .map_or(SqlSourceEvidence::Unavailable, classify_sql_source);
        if evidence != SqlSourceEvidence::Definition {
            if let Some(base) = self.revisions.read_base(&path) {
                evidence = evidence.max(classify_sql_source(&base));
            }
        }
        for patch in self
            .collected
            .diff_files
            .iter()
            .filter(|diff| diff.path == path || diff.old_path.as_ref() == Some(&path))
        {
            if evidence == SqlSourceEvidence::Definition {
                break;
            }
            // Rename and copy headers are the only patches with an old path.
            // Recover a missing endpoint from the complete opposite side.
            let patch_input = match (&patch.old_path, current.as_deref()) {
                // Copy hunks describe the destination. An edited source has its own patch.
                (Some(old), Some(_)) if old == &path && patch.status == DiffFileStatus::Copied => {
                    continue;
                }
                (Some(old), None) => {
                    let reverse = old == &path;
                    let opposite = if reverse { &patch.path } else { old };
                    self.revisions
                        .read_head_or_checkout(opposite)
                        .into_source()
                        .and_then(|source| {
                            apply_unified_hunks(&source.replace("\r\n", "\n"), patch, reverse).ok()
                        })
                        .map_or(SqlSourceEvidence::Unavailable, |source| {
                            classify_sql_source(&source)
                        })
                }
                (_, source) => patch_evidence(patch, source),
            };
            evidence = evidence.max(patch_input);
        }
        let result = match evidence {
            SqlSourceEvidence::Unavailable => Some("SQL file with unavailable contents"),
            SqlSourceEvidence::Other => None,
            SqlSourceEvidence::ParseError => Some("SQL file with a parse error"),
            SqlSourceEvidence::Definition => Some("SQL object definition"),
        };
        self.sql_inputs
            .lock()
            .expect("prepared sql-input cache mutex poisoned")
            .insert(path, result);
        result
    }
}

fn patch_evidence(patch: &DiffFile, current: Option<&str>) -> SqlSourceEvidence {
    if let Some(source) = current {
        let normalized = source.replace("\r\n", "\n");
        if let Ok(other) = apply_unified_hunks(&normalized, patch, true)
            .or_else(|_| apply_unified_hunks(&normalized, patch, false))
        {
            return classify_sql_source(&other);
        }
    }
    // Without a matching checkout, preserve context on each side separately
    // so a multiline CREATE is never spliced into its replacement.
    [
        patch.removed_with_context_in_order(),
        patch.added_with_context_in_order(),
    ]
    .into_iter()
    .filter(|lines| !lines.is_empty())
    .map(|lines| classify_sql_source(&lines.join("\n")))
    .max()
    .unwrap_or(SqlSourceEvidence::Unavailable)
}
