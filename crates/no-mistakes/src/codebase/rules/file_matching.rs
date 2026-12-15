pub(crate) use no_mistakes_rules_actions::rules::file_matching::{matching_files, FileMatcher};

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod tests;
