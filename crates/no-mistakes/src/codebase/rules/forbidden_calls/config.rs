use super::RULE_ID;
use crate::config::v2::schema::StringOrList;
use anyhow::{bail, Result};
use serde::Deserialize;

mod arguments;
mod targets;
pub(super) use super::super::call_policy::root::{
    validate_exclude_roots, validate_roots, validate_roots_non_empty, FunctionSelector, Root,
};
pub(super) use arguments::{
    ArgumentConditions, ArgumentPredicate, Condition, Literal, UnknownArguments,
};

#[derive(Debug, Deserialize, Default)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub(in crate::codebase::rules) struct Options {
    pub(super) rust: bool,
    pub(super) csharp: bool,
    pub(super) swift: bool,
    pub(super) roots: Vec<Root>,
    pub(super) exclude_roots: Option<StringOrList>,
    pub(super) traversal: Traversal,
    pub(super) max_depth: Option<usize>,
    pub(super) unknown_calls: UnknownCalls,
    pub(super) unknown_arguments: UnknownArguments,
    pub(super) targets: Vec<Target>,
    pub(super) invocations: Vec<Invocation>,
}
#[derive(Debug, Clone, Copy, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub(super) enum Traversal {
    #[default]
    Direct,
    File,
    Transitive,
}
#[derive(Debug, Deserialize, Default, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub(super) enum UnknownCalls {
    #[default]
    Finding,
    Ignore,
}
#[derive(Debug, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(super) enum Invocation {
    Call,
    Construct,
}
#[derive(Debug, Deserialize)]
#[serde(try_from = "targets::TargetFields")]
pub(super) enum Target {
    Global(GlobalTarget),
    Exact(ExactTarget),
    Terminal(TerminalTarget),
    ModuleExport(ModuleExportTarget),
    Function(FunctionTarget),
}
#[derive(Debug)]
pub(super) struct GlobalTarget {
    pub(super) global: String,
    pub(super) when_arguments: Option<ArgumentConditions>,
}
#[derive(Debug)]
pub(super) struct ExactTarget {
    pub(super) exact: String,
    pub(super) when_arguments: Option<ArgumentConditions>,
}
#[derive(Debug)]
pub(super) struct TerminalTarget {
    pub(super) terminal: String,
    pub(super) when_arguments: Option<ArgumentConditions>,
}
#[derive(Debug)]
pub(super) struct ModuleExportTarget {
    pub(super) module_export: ModuleExportSelector,
    pub(super) when_arguments: Option<ArgumentConditions>,
}
#[derive(Debug)]
pub(super) struct FunctionTarget {
    pub(super) function: FunctionSelector,
    pub(super) when_arguments: Option<ArgumentConditions>,
}
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct ModuleExportSelector {
    pub(super) module: String,
    pub(super) export: String,
}
impl Options {
    pub(super) fn native(&self) -> bool {
        self.rust || self.csharp || self.swift
    }
}

fn validate_native(options: &Options) -> Result<()> {
    if options.swift && (options.rust || options.csharp) {
        bail!("{RULE_ID}: use separate applications for Swift and other languages");
    }
    if options.rust && options.csharp {
        bail!("{RULE_ID}: use separate applications for Rust and C#");
    }
    if options.native() {
        let language = match (options.rust, options.csharp) {
            (true, _) => "Rust",
            (_, true) => "C#",
            _ => "Swift",
        };
        if options.roots.iter().any(|root| {
            !matches!(
                root,
                Root::File(_) | Root::Function(_) | Root::Glob(_) | Root::Module(_)
            )
        }) {
            bail!("{RULE_ID}: {language} supports file, function, glob and module roots");
        }
        if options
            .targets
            .iter()
            .any(|target| !matches!(target, Target::Function(_)) || target.arguments().is_some())
        {
            bail!("{RULE_ID}: {language} requires function targets without whenArguments");
        }
        if options.rust
            && options
                .invocations
                .iter()
                .any(|kind| matches!(kind, Invocation::Construct))
        {
            bail!("{RULE_ID}: Rust supports call invocations only");
        }
    }
    Ok(())
}

pub(in crate::codebase::rules) fn validate(options: &Options) -> Result<()> {
    validate_roots_non_empty(RULE_ID, &options.roots)?;
    validate_native(options)?;
    if options.targets.is_empty() && options.unknown_calls != UnknownCalls::Finding {
        bail!("{RULE_ID}: each application requires targets or unknownCalls: finding");
    }
    if options.max_depth == Some(0) {
        bail!("{RULE_ID}: maxDepth must be greater than zero");
    }
    validate_roots(RULE_ID, &options.roots)?;
    validate_exclude_roots(RULE_ID, options.exclude_roots.as_ref())?;
    for target in &options.targets {
        if let Some(conditions) = target.arguments() {
            arguments::validate(conditions)?;
        }
        match target {
            Target::Global(GlobalTarget { global, .. })
            | Target::Exact(ExactTarget { exact: global, .. })
            | Target::Terminal(TerminalTarget {
                terminal: global, ..
            }) if global.is_empty() => {
                bail!("{RULE_ID}: call target names must not be empty")
            }
            Target::ModuleExport(ModuleExportTarget { module_export, .. })
                if module_export.module.is_empty() || module_export.export.is_empty() =>
            {
                bail!("{RULE_ID}: moduleExport requires non-empty module and export values")
            }
            Target::Function(FunctionTarget { function, .. })
                if function.file.is_empty() || function.symbol.is_empty() =>
            {
                bail!("{RULE_ID}: function requires non-empty file and symbol values")
            }
            _ => {}
        }
    }
    Ok(())
}

/// The call graph gives a global target this name only when nothing in scope
/// shadows the global object, so a local `window` never reaches this match.
pub(super) fn names_global(name: &str, selected: &str) -> bool {
    name == selected
        || name.split_once('.').is_some_and(|(object, member)| {
            matches!(object, "window" | "globalThis" | "self" | "global") && member == selected
        })
}

impl Target {
    pub(super) fn arguments(&self) -> Option<&ArgumentConditions> {
        match self {
            Self::Global(target) => target.when_arguments.as_ref(),
            Self::Exact(target) => target.when_arguments.as_ref(),
            Self::Terminal(target) => target.when_arguments.as_ref(),
            Self::ModuleExport(target) => target.when_arguments.as_ref(),
            Self::Function(target) => target.when_arguments.as_ref(),
        }
    }
}
