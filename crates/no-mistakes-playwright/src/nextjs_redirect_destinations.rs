use std::path::{Path, PathBuf};

pub mod config;
pub mod delegate;
pub mod extract;
pub mod options;
pub mod routes;
pub mod scan;
pub mod static_values;
pub mod words;

pub const RULE_ID: &str = "nextjs-redirect-destinations";

pub trait AliasResolver: Sync {
    fn resolve_alias(&self, specifier: &str, from: &Path) -> Option<Option<PathBuf>>;
}

#[cfg(test)]
mod tests;
