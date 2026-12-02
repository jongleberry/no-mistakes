use super::BaselineEntry;
use crate::codebase::check_facts::CheckFactPlan;
use std::path::Path;

#[doc(hidden)]
#[derive(Clone, Copy)]
pub enum BaselineCoverage {
    Incomplete,
    Complete {
        embedded_sql: bool,
        native_sql: bool,
    },
}

impl BaselineCoverage {
    pub fn planned(plan: &CheckFactPlan) -> Self {
        Self::Complete {
            embedded_sql: plan.embedded_sql || !plan.sql_identifier_profiles.is_empty(),
            native_sql: plan.postgres_schema || plan.postgres_dml,
        }
    }

    pub(super) fn checked(self, entry: &BaselineEntry) -> bool {
        match (self, entry.kind.as_str()) {
            (Self::Complete { native_sql, .. }, "unanalyzable")
                if Path::new(&entry.file)
                    .extension()
                    .is_some_and(|ext| ext == "sql") =>
            {
                native_sql
            }
            (Self::Complete { embedded_sql, .. }, "unanalyzable" | "unproven-query") => {
                embedded_sql
            }
            _ => true,
        }
    }
}
