pub use no_mistakes_lockfile::keyed_diff::{diff, diff_entries, KeyChanges, KeyFormat, KeyOptions};
pub(crate) use no_mistakes_lockfile::keyed_diff::{diff_with_presence, nuget_entries};

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
