use anyhow::Result;
use globset::{Glob, GlobSet, GlobSetBuilder};
pub use no_mistakes_rule_kernel::paths::normalize_glob;

/// Compile normalized glob patterns into a `GlobSet`, returning `None` for empty slices.
pub fn build_globset(patterns: &[String]) -> Result<Option<GlobSet>> {
    if patterns.is_empty() {
        return Ok(None);
    }
    let mut builder = GlobSetBuilder::new();
    for pattern in patterns {
        let pattern = normalize_glob(pattern);
        builder.add(Glob::new(&pattern)?);
    }
    Ok(Some(builder.build()?))
}
