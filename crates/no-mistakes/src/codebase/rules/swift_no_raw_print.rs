use super::masked_source::FileAllow;
use anyhow::Result;
use serde::Deserialize;
use std::path::Path;

mod scan;

pub use no_mistakes_rules_quality::swift_no_raw_print::{DEFAULT_MESSAGE, RULE_ID};

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(crate) struct Options {
    pub(crate) allow: Vec<String>,
    pub(crate) message: Option<String>,
}

pub(in crate::codebase::rules) struct CompiledOptions {
    pub(super) print: regex::Regex,
    pub(super) allow: FileAllow,
    pub(super) message: String,
}

super::masked_source_rule_entrypoints!(compile_options, is_swift_file, scan::check_file);

pub(in crate::codebase::rules) fn compile_options(opts: Options) -> Result<CompiledOptions> {
    Ok(CompiledOptions {
        print: regex::Regex::new(r"(?:^|[^\w.])(?:Swift\.)?print\s*\(").expect("print pattern"),
        allow: FileAllow::new(&opts.allow, &format!("{RULE_ID} allow"))?,
        message: match opts.message.filter(|hint| !hint.is_empty()) {
            Some(hint) => format!("{DEFAULT_MESSAGE} {hint}"),
            None => DEFAULT_MESSAGE.to_string(),
        },
    })
}

fn is_swift_file(path: &Path) -> bool {
    path.extension().and_then(|ext| ext.to_str()) == Some("swift")
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
