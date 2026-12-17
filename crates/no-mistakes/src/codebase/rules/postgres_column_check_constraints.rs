pub use no_mistakes_postgres_rules::column_check_constraints::{
    compile, evaluate, Compiled, Options, PostgresColumnCheckAllowEntry,
    PostgresColumnCheckConstraintsOptions, PostgresColumnCheckPredicate,
    PostgresColumnCheckRequirement, RULE_ID,
};

super::prepared_rule_entrypoints!(super::check_prepared_schema_rule, compile_applications);

super::entrypoints::column_allowance_shape_rule!(compile, evaluate, Options);

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod tests;
