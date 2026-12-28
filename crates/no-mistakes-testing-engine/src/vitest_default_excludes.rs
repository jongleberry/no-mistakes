mod arrays;
mod copies;
mod extract;
mod objects;
mod spreads;
pub use objects::{Candidate, Export};
mod validate;

pub use crate::ids::VITEST_DEFAULT_EXCLUDES as RULE_ID;
pub use extract::collect_prepared;
use no_mistakes_rule_kernel::config::rules::entry_message::with_message;
use no_mistakes_rule_kernel::finding::RuleFinding;
use rustc_hash::{FxHashMap, FxHashSet};
use serde::Deserialize;
pub use spreads::has_candidate_exports;
use std::path::PathBuf;
pub use validate::{collect_option_errors, invalid};

const DEFAULT_GLOBS: [&str; 2] = ["**/node_modules/**", "**/.git/**"];

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Options {
    #[serde(default)]
    pub config: Option<String>,
    #[serde(default)]
    pub files: Vec<String>,
    #[serde(default = "default_globs")]
    pub required_globs: Vec<String>,
}

fn default_globs() -> Vec<String> {
    DEFAULT_GLOBS.into_iter().map(str::to_owned).collect()
}

#[derive(Default)]
pub struct CollectedExcludes {
    pub default_export: Vec<Candidate>,
    pub test_literals: Vec<Candidate>,
    pub exports: FxHashMap<String, Export>,
}

#[derive(Clone, Debug, Eq, Hash, PartialEq, Ord, PartialOrd)]
pub struct SpreadImport {
    pub specifier: String,
    pub name: String,
}

pub type ResolvedSpreads = FxHashMap<PathBuf, Imports>;

pub type Imports = FxHashMap<SpreadImport, Export>;
#[derive(Clone)]
pub struct ExcludeArray {
    uncertain_override: bool,
    pub line: usize,
    pub globs: FxHashSet<String>,
    pub spreads_config_defaults: bool,
    pub imports: Vec<SpreadImport>,
    pub unknown: bool,
    pub var_spread: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum CheckMode {
    DefaultExport,
    TestLiterals,
}

pub fn only_var_unknown(array: &ExcludeArray, imports: Option<&Imports>) -> bool {
    array.var_spread
        && !array.unknown
        && !array.uncertain_override
        && array.imports.iter().all(|import| {
            imports.is_some_and(|imports| matches!(imports.get(import), Some(Export::Array(_))))
        })
}

pub fn finding_for(
    array: &ExcludeArray,
    required_globs: &[String],
    custom_message: Option<&str>,
    file: &str,
    imports: Option<&Imports>,
) -> Option<RuleFinding> {
    if array.spreads_config_defaults {
        return None;
    }
    let lookup = |import: &SpreadImport| match imports?.get(import)? {
        Export::Array(items) => Some(items),
        _ => None,
    };
    let missing: Vec<_> = required_globs
        .iter()
        .filter(|glob| {
            !array.globs.contains(glob.as_str())
                && !array
                    .imports
                    .iter()
                    .filter_map(lookup)
                    .any(|globs| globs.contains(glob.as_str()))
        })
        .map(String::as_str)
        .collect();
    if missing.is_empty() {
        return None;
    }
    let unknown = array.uncertain_override
        || array.unknown
        || array.var_spread
        || array.imports.iter().any(|import| lookup(import).is_none());
    let message = if array.uncertain_override {
        "A later spread may replace test.exclude. Use a literal object or a statically known const object for the spread.".into()
    } else if unknown {
        "test.exclude contains an unanalyzable spread or entry. Use a literal string array or a statically known const array for each spread.".into()
    } else {
        format!(
            "Add {} to test.exclude. Setting test.exclude replaces Vitest's default exclusions.",
            missing.join(", ")
        )
    };
    Some(RuleFinding {
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
        rule: RULE_ID.into(),
        file: file.to_owned(),
        line: array.line,
        message: with_message(custom_message, message),
        import: None,
        target: unknown.then(|| "unanalyzable".into()),
    })
}
