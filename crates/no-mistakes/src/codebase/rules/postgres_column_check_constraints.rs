pub use no_mistakes_postgres_rules::column_check_constraints::{
    compile, evaluate, Compiled, Options, PostgresColumnCheckAllowEntry,
    PostgresColumnCheckConstraintsOptions, PostgresColumnCheckPredicate,
    PostgresColumnCheckRequirement, RULE_ID,
};

super::schema_rule_with_config_entries!();

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod tests;
