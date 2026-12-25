use super::masked_source::FileAllow;
use anyhow::Result;
use serde::Deserialize;
use std::path::Path;

mod scan;

pub use no_mistakes_rules_quality::swift_viewmodel_main_actor::{
    DEFAULT_ATTRIBUTE, DEFAULT_MESSAGE, DEFAULT_SUFFIX, RULE_ID,
};

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(crate) struct Options {
    pub(crate) suffix: Option<String>,
    pub(crate) attribute: Option<String>,
    pub(crate) allow: Vec<String>,
    pub(crate) message: Option<String>,
}

pub(in crate::codebase::rules) struct CompiledOptions {
    pub(super) suffix: String,
    pub(super) attribute: String,
    pub(super) allow: FileAllow,
    pub(super) message: String,
}

super::masked_diagnostic_rule_entrypoints!(compile_options, is_swift_file, scan::scan);

pub(in crate::codebase::rules) fn compile_options(opts: Options) -> Result<CompiledOptions> {
    Ok(CompiledOptions {
        suffix: match opts.suffix.filter(|s| !s.is_empty()) {
            Some(suffix) => suffix,
            None => DEFAULT_SUFFIX.to_string(),
        },
        attribute: match opts.attribute.filter(|s| !s.is_empty()) {
            Some(attribute) => attribute,
            None => DEFAULT_ATTRIBUTE.to_string(),
        },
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

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod tests;
