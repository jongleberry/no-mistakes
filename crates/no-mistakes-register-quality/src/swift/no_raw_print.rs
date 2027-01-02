use anyhow::Result;
use no_mistakes_core::codebase::rules::masked_source::FileAllow;
pub use no_mistakes_rules_quality::swift_no_raw_print::{DEFAULT_MESSAGE, RULE_ID};
use serde::Deserialize;

mod scan;

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(crate) struct Options {
    pub(crate) allow: Vec<String>,
    pub(crate) message: Option<String>,
}

pub(crate) struct CompiledOptions {
    pub(super) print: regex::Regex,
    pub(super) allow: FileAllow,
    pub(super) message: String,
}

super::swift_masked_diagnostics!(RULE_ID, compile_options, "print", scan::detect);

pub(crate) fn compile_options(opts: Options) -> Result<CompiledOptions> {
    Ok(CompiledOptions {
        print: regex::Regex::new(r"(?:^|[^\w.])(?:Swift\.)?print\s*\(").expect("print pattern"),
        allow: FileAllow::new(&opts.allow, &format!("{RULE_ID} allow"))?,
        message: match opts.message.filter(|hint| !hint.is_empty()) {
            Some(hint) => format!("{DEFAULT_MESSAGE} {hint}"),
            None => DEFAULT_MESSAGE.to_string(),
        },
    })
}
