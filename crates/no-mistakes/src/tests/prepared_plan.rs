use super::TestFramework;
use no_mistakes_postgres_sql::parse_postgres_sql;
use sqlparser::ast::Statement;
use std::path::PathBuf;

#[doc(hidden)]
pub mod revisions;

#[doc(hidden)]
#[derive(Clone, Debug)]
pub enum ResolutionChange {
    None,
    Named,
    Directory(PathBuf),
}
#[derive(Clone, Debug)]
pub struct LockfileChangedPackage {
    pub package_name: String,
    pub lockfile_rel: String,
    #[doc(hidden)]
    pub manifest_scope: Vec<PathBuf>,
    #[doc(hidden)]
    pub resolution_change: ResolutionChange,
    pub warn_if_untraceable: bool,
}

pub fn javascript_dependency_framework(framework: Option<TestFramework>) -> bool {
    matches!(
        framework,
        None | Some(
            TestFramework::Vitest
                | TestFramework::Playwright
                | TestFramework::Jest
                | TestFramework::Bun
                | TestFramework::Node
        )
    )
}

#[doc(hidden)]
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SqlSourceEvidence {
    Unavailable,
    Other,
    ParseError,
    Definition,
}

#[doc(hidden)]
pub fn classify_sql_source(source: &str) -> SqlSourceEvidence {
    match parse_postgres_sql(source) {
        Ok(statements) if statements.iter().any(defines_sql_object) => {
            SqlSourceEvidence::Definition
        }
        Ok(_) => SqlSourceEvidence::Other,
        Err(_) => SqlSourceEvidence::ParseError,
    }
}

fn defines_sql_object(statement: &Statement) -> bool {
    matches!(
        statement,
        Statement::CreateView(_)
            | Statement::CreateFunction(_)
            | Statement::CreateTrigger(_)
            | Statement::CreateType { .. }
            | Statement::CreateTable(_)
    )
}
