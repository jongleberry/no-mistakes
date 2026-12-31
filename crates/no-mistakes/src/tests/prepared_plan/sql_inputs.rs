use super::PreparedTestPlanRequest;
use crate::tests::config_invalidation::apply_unified_hunks;
use crate::tests::diff_parser::DiffFile;
use no_mistakes_postgres_sql::parse_postgres_sql;
use sqlparser::ast::Statement;
use std::path::Path;

impl PreparedTestPlanRequest {
    // Several runners can miss the same change in one impacted-checks request.
    pub fn unaccounted_sql_input(&self, file: &str) -> Option<&'static str> {
        let path = crate::config::resolve(&self.root, Path::new(file));
        *self.sql_inputs.entry(path.clone()).or_insert_with(|| {
            let mut evidence = SqlEvidence::Unavailable;
            let mut current = self.revisions.read_after(&path);
            // An explicit diff has no implied Git head. The checkout can
            // represent either side, so try the patch in both directions.
            if self.revisions.is_diff_only() {
                if let Ok(checkout) = self.sources.read_path(&path) {
                    current = Some(checkout);
                }
            }
            if let Some(source) = &current {
                evidence = classify(source);
            }
            if evidence != SqlEvidence::Definition {
                if let Some(base) = self.revisions.read_base(&path) {
                    evidence = evidence.max(classify(&base));
                }
            }
            for patch in self
                .collected
                .diff_files
                .iter()
                .filter(|diff| diff.path == path)
            {
                if evidence == SqlEvidence::Definition {
                    break;
                }
                evidence = evidence.max(patch_evidence(patch, current.as_deref()));
            }
            match evidence {
                SqlEvidence::Unavailable => Some("SQL file with unavailable contents"),
                SqlEvidence::Other => None,
                SqlEvidence::ParseError => Some("SQL file with a parse error"),
                SqlEvidence::Definition => Some("SQL object definition"),
            }
        })
    }
}

// Keep the strongest evidence across sides. In particular, a readable query
// rules out an unavailable-input warning but cannot erase a removed definition.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum SqlEvidence {
    Unavailable,
    Other,
    ParseError,
    Definition,
}

fn patch_evidence(patch: &DiffFile, current: Option<&str>) -> SqlEvidence {
    if let Some(source) = current {
        let normalized = source.replace("\r\n", "\n");
        if let Ok(other) = apply_unified_hunks(&normalized, patch, true)
            .or_else(|_| apply_unified_hunks(&normalized, patch, false))
        {
            return classify(&other);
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
    .map(|lines| classify(&lines.join("\n")))
    .max()
    .unwrap_or(SqlEvidence::Unavailable)
}

fn classify(source: &str) -> SqlEvidence {
    match parse_postgres_sql(source) {
        Ok(statements) if statements.iter().any(defines_object) => SqlEvidence::Definition,
        Ok(_) => SqlEvidence::Other,
        Err(_) => SqlEvidence::ParseError,
    }
}

fn defines_object(statement: &Statement) -> bool {
    matches!(
        statement,
        Statement::CreateView(_)
            | Statement::CreateFunction(_)
            | Statement::CreateTrigger(_)
            | Statement::CreateType { .. }
            | Statement::CreateTable(_)
    )
}
