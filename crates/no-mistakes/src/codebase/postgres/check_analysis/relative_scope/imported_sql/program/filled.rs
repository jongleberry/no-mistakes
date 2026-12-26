use crate::codebase::postgres::RecoveredSql;

pub(in crate::codebase::postgres::check_analysis::relative_scope::imported_sql) struct Filled {
    pub(in crate::codebase::postgres::check_analysis::relative_scope::imported_sql) texts:
        Vec<RecoveredSql>,
    pub(in crate::codebase::postgres::check_analysis::relative_scope::imported_sql) contributes_sql:
        bool,
    /// Each text already holds what the helper read from [`ImportedSite::base`],
    /// so it replaces the literal written before the hole.
    pub(in crate::codebase::postgres::check_analysis::relative_scope::imported_sql) replaces_base:
        bool,
}
