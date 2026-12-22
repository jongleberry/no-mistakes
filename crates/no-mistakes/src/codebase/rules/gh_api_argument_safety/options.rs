//! Option schema and validation for the Rust `gh-api-argument-safety` check rule.

use super::RULE_ID;
use anyhow::Result;
use globset::{GlobSet, GlobSetBuilder};
use no_mistakes_rule_kernel::validate_options::{invalid, nonblank, option, repository_glob};
use serde::Deserialize;

const MAX_WRAPPERS: usize = 64;
const MAX_POSITION: usize = 32;

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct Options {
    pub wrappers: Vec<WrapperOption>,
    pub shell_files: Vec<String>,
    pub endpoint_message: Option<String>,
    pub method_message: Option<String>,
    pub shell_quoting_message: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WrapperOption {
    pub module: String,
    pub export: String,
    pub argument_position: Option<usize>,
    pub program_position: Option<usize>,
    #[serde(default = "default_true")]
    pub includes_api: bool,
}

#[derive(Debug, Clone)]
pub(super) struct CompiledWrapper {
    pub(super) module: String,
    pub(super) export: String,
    pub(super) program_index: Option<usize>,
    pub(super) argv_index: usize,
    pub(super) includes_api: bool,
}

#[derive(Debug)]
pub(super) struct CompiledOptions {
    pub(super) wrappers: Vec<CompiledWrapper>,
    pub(super) shell_files: Option<GlobSet>,
    pub(super) endpoint_message: Option<String>,
    pub(super) method_message: Option<String>,
    pub(super) shell_quoting_message: Option<String>,
}

pub(super) fn compile_options(options: &Options) -> Result<CompiledOptions> {
    if options.wrappers.len() > MAX_WRAPPERS {
        return Err(invalid(
            RULE_ID,
            option("wrappers"),
            format!("supports at most {MAX_WRAPPERS} entries"),
        ));
    }
    let mut wrappers = Vec::with_capacity(options.wrappers.len());
    for (index, entry) in options.wrappers.iter().enumerate() {
        wrappers.push(compile_wrapper(index, entry)?);
    }
    let shell_files = if options.shell_files.is_empty() {
        None
    } else {
        let mut builder = GlobSetBuilder::new();
        for (index, pattern) in options.shell_files.iter().enumerate() {
            nonblank(RULE_ID, option("shellFiles").index(index), pattern)?;
            let glob = repository_glob(pattern)
                .map_err(|error| invalid(RULE_ID, option("shellFiles").index(index), error))?;
            builder.add(glob);
        }
        Some(
            builder
                .build()
                .map_err(|error| invalid(RULE_ID, option("shellFiles"), error))?,
        )
    };
    Ok(CompiledOptions {
        wrappers,
        shell_files,
        endpoint_message: validate_message("endpointMessage", options.endpoint_message.as_deref())?,
        method_message: validate_message("methodMessage", options.method_message.as_deref())?,
        shell_quoting_message: validate_message(
            "shellQuotingMessage",
            options.shell_quoting_message.as_deref(),
        )?,
    })
}

fn compile_wrapper(index: usize, entry: &WrapperOption) -> Result<CompiledWrapper> {
    let base = option("wrappers").index(index);
    nonblank(RULE_ID, base.clone().key("module"), &entry.module)?;
    nonblank(RULE_ID, base.clone().key("export"), &entry.export)?;
    if let Some(pos) = entry.argument_position {
        if !(1..=MAX_POSITION).contains(&pos) {
            return Err(invalid(
                RULE_ID,
                base.clone().key("argumentPosition"),
                format!("must be between 1 and {MAX_POSITION}"),
            ));
        }
    }
    if let Some(pos) = entry.program_position {
        if !(1..=MAX_POSITION).contains(&pos) {
            return Err(invalid(
                RULE_ID,
                base.clone().key("programPosition"),
                format!("must be between 1 and {MAX_POSITION}"),
            ));
        }
    }
    let (program_index, argv_index) = match (entry.program_position, entry.argument_position) {
        (None, None) => (Some(0), 1),
        (None, Some(arg_pos)) => (None, arg_pos - 1),
        (Some(_), None) => {
            return Err(invalid(
                RULE_ID,
                base.key("argumentPosition"),
                "is required when programPosition is set",
            ));
        }
        (Some(prog_pos), Some(arg_pos)) if prog_pos == arg_pos => {
            return Err(invalid(
                RULE_ID,
                base.key("argumentPosition"),
                "must differ from programPosition",
            ));
        }
        (Some(prog_pos), Some(arg_pos)) => (Some(prog_pos - 1), arg_pos - 1),
    };
    Ok(CompiledWrapper {
        module: entry.module.trim().to_owned(),
        export: entry.export.trim().to_owned(),
        program_index,
        argv_index,
        includes_api: entry.includes_api,
    })
}

fn validate_message(field: &str, value: Option<&str>) -> Result<Option<String>> {
    value
        .map(|text| {
            nonblank(RULE_ID, option(field), text)?;
            Ok(text.to_owned())
        })
        .transpose()
}
