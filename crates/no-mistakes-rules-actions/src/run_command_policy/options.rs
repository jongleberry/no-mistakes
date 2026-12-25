use anyhow::Result;
use regex::Regex;
use serde::Deserialize;

mod compile;

#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
pub struct Options {
    pub commands: Vec<CommandPolicyOption>,
    pub include: Vec<String>,
    pub shell_files: Vec<String>,
    pub require_wrapper: Option<RequireWrapperOption>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct RequireWrapperOption {
    pub command: String,
    #[serde(default)]
    pub except: Vec<Vec<String>>,
    #[serde(default)]
    pub max_per_step: Option<usize>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
pub struct CommandPolicyOption {
    pub command: Vec<String>,
    pub value_flags: Vec<String>,
    pub when_any_args: Vec<ArgOption>,
    pub unless_any_args: Vec<ArgOption>,
    pub require_args: Vec<ArgOption>,
    pub require_any_args: Vec<ArgOption>,
    pub forbid_arg_patterns: Vec<ForbiddenPatternOption>,
    pub require_env: Vec<String>,
    pub message: Option<String>,
}

#[derive(Debug)]
pub enum ArgOption {
    Single(String),
    Sequence(Vec<String>),
}

no_mistakes_rule_kernel::option_shapes!(ArgOption, "an argument or a list of arguments that follow each other", string => Single, list => Sequence);

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct ForbiddenPatternOption {
    pub pattern: String,
    #[serde(default)]
    pub scope: ArgScope,
    #[serde(default)]
    pub message: Option<String>,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum ArgScope {
    #[default]
    Any,
    Positional,
}

pub struct CompiledOptions {
    pub(crate) commands: Vec<CompiledPolicy>,
    pub include: Vec<String>,
    pub shell_files: Vec<String>,
    pub(crate) require_wrapper: Option<CompiledWrapper>,
}

impl CompiledOptions {
    pub fn has_checks(&self) -> bool {
        !self.commands.is_empty() || self.require_wrapper.is_some()
    }
}

pub(crate) struct CompiledWrapper {
    pub(crate) command: String,
    /// Policies with a command and no argument checks, so `except` matches
    /// exactly the way `commands[].command` does.
    pub(crate) except: Vec<CompiledPolicy>,
    /// How many wrapped commands one step may start one after another.
    pub(crate) max_per_step: Option<usize>,
}

#[derive(Default)]
pub(crate) struct CompiledPolicy {
    pub(crate) command: Vec<String>,
    pub(crate) label: String,
    pub(crate) value_flags: Vec<String>,
    pub(crate) when_any_args: Vec<ArgMatcher>,
    pub(crate) unless_any_args: Vec<ArgMatcher>,
    pub(crate) require_args: Vec<ArgMatcher>,
    pub(crate) require_any_args: Vec<ArgMatcher>,
    pub(crate) forbid_arg_patterns: Vec<CompiledForbiddenPattern>,
    pub(crate) require_env: Vec<String>,
    pub(crate) message: Option<String>,
}

pub(crate) struct ArgMatcher {
    pub(crate) tokens: Vec<String>,
    pub(crate) label: String,
}

pub(crate) struct CompiledForbiddenPattern {
    pub(crate) raw: String,
    pub(crate) regex: Regex,
    pub(crate) scope: ArgScope,
    pub(crate) message: Option<String>,
}

pub fn compile(options: Options) -> Result<CompiledOptions> {
    compile::compile(options)
}

#[cfg(test)]
pub(crate) mod tests;
