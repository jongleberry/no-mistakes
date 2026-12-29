pub use no_mistakes_actions_engine::file_matching::matching_files;
pub(crate) use no_mistakes_actions_engine::file_matching::FileMatcher;

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod tests;
