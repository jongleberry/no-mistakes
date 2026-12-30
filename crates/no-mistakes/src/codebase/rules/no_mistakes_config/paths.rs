use super::field::Field;
use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use std::path::Path;

mod collect;

#[doc(hidden)]
pub use collect::frameworks;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    File,
    Directory,
    LiteralRoot,
    Glob,
    RepositoryFileGlob,
    Selector,
}

pub struct Ref {
    pub field: String,
    pub origin: Option<crate::config::source_locations::ConfigPath>,
    #[doc(hidden)]
    pub rule_index: Option<usize>,
    pub kind: Kind,
    /// The path as the author wrote it, for messages.
    pub value: String,
    /// What to match instead of `value`, when a project root in it needs escaping.
    pub glob: Option<String>,
}

/// Every path the config names. `origins` adds each one's path in the merged config.
pub fn references(config: &NoMistakesConfig, origins: bool) -> Vec<Ref> {
    let mut refs = required_references(config, origins);
    for (field, value) in collect::test_paths::runner_globs(config, origins) {
        collect::push(&mut refs, field, Kind::Glob, &value);
    }
    refs
}

/// Both path checks require literal runner configs. Runner globs are optional
/// and are checked once against the complete inventory by `runner_warnings`.
pub fn required_references(config: &NoMistakesConfig, origins: bool) -> Vec<Ref> {
    let mut refs = Vec::new();
    collect::collect(config, &mut refs, origins);
    refs
}

#[doc(hidden)]
pub fn runner_warnings(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[std::path::PathBuf],
) -> Result<Vec<String>> {
    use crate::codebase::ts_source::relative_slash_path;
    use no_mistakes_config::v2::discover::compile_runner_glob;

    let mut warnings = Vec::new();
    for (field, pattern) in collect::test_paths::runner_globs(config, false) {
        let matcher = compile_runner_glob(&field.label, &pattern)
            .map_err(anyhow::Error::msg)?
            .compile_matcher();
        if !files
            .iter()
            .any(|file| matcher.is_match(relative_slash_path(root, file)))
        {
            warnings.push(format!(
                "{}: `{pattern}` matches no visible runner configs. Check the pattern if you expected a match.",
                field.label
            ));
        }
    }
    Ok(warnings)
}
