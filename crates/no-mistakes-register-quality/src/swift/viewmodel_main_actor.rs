use anyhow::Result;
use no_mistakes_core::codebase::rules::masked_source::FileAllow;
pub use no_mistakes_rules_quality::swift_viewmodel_main_actor::{
    DEFAULT_ATTRIBUTE, DEFAULT_MESSAGE, DEFAULT_SUFFIX, RULE_ID,
};
use serde::Deserialize;

mod scan;

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(crate) struct Options {
    pub(crate) suffix: Option<String>,
    pub(crate) attribute: Option<String>,
    pub(crate) allow: Vec<String>,
    pub(crate) message: Option<String>,
}

pub(crate) struct CompiledOptions {
    pub(super) suffix: String,
    pub(super) attribute: String,
    pub(super) allow: FileAllow,
    pub(super) message: String,
}

super::swift_masked_diagnostics!(RULE_ID, compile_options, "class", scan::detect);

pub(crate) fn compile_options(opts: Options) -> Result<CompiledOptions> {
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
