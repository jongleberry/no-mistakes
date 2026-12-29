//! PostgreSQL rule registration above `no-mistakes-core`.

use no_mistakes_core::codebase::rules::postgres_hooks;
use no_mistakes_core::codebase::rules::rule_set::{
    PostgresCatalogIncompleteWarnings, PostgresLockInventoryHooks, PostgresRules,
};

pub static RULES: PostgresRules = PostgresRules {
    validate: postgres_hooks::validate,
    run_filesystem: postgres_hooks::run_filesystem,
    run_graph: postgres_hooks::run_graph,
    catalog_incomplete_warnings: PostgresCatalogIncompleteWarnings {
        finite_text_first_unknown_type: postgres_hooks::finite_text_first_unknown_type,
        table_shape_checks_column_types: postgres_hooks::table_shape_checks_column_types,
        lifecycle_first_unknown_type: postgres_hooks::lifecycle_first_unknown_type,
        catalog_counts_trigger_functions_unresolved:
            postgres_hooks::catalog_counts_trigger_functions_unresolved,
    },
    lock_inventory: PostgresLockInventoryHooks {
        require_standalone_application: postgres_hooks::require_standalone_lock_inventory,
        collect_inventory: postgres_hooks::collect_lock_inventory,
    },
};

#[cfg(test)]
mod tests;
