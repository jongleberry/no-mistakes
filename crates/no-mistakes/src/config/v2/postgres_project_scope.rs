pub use no_mistakes_config::v2::postgres_project_pattern;
#[doc(hidden)]
pub use no_mistakes_config::v2::postgres_root_prefix;
#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
use no_mistakes_config::v2::{
    apply_postgres_project_scope_effects, materialize_postgres_project_scope as materialize,
    postgres_project_scope_narrow as narrow,
};

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod tests;
#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod tests_effects;
