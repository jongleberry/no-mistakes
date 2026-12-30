use super::{
    ArgumentConditions, ExactTarget, FunctionSelector, FunctionTarget, GlobalTarget,
    ModuleExportSelector, ModuleExportTarget, Target, TerminalTarget,
};
use no_mistakes_rule_kernel::config::option_shapes::{exactly_one, present};
use serde::Deserialize;

const TARGET_SHAPES: &str =
    "a target sets one of `global`, `exact`, `terminal`, `moduleExport` or `function`";

/// Every field of a target, so that a wrong one is reported at its own path.
#[derive(Deserialize)]
#[serde(
    rename_all = "camelCase",
    deny_unknown_fields,
    expecting = "a mapping with one of `global`, `exact`, `terminal`, `moduleExport` or `function`"
)]
pub(super) struct TargetFields {
    #[serde(default, deserialize_with = "present")]
    global: Option<String>,
    #[serde(default, deserialize_with = "present")]
    exact: Option<String>,
    #[serde(default, deserialize_with = "present")]
    terminal: Option<String>,
    #[serde(default, deserialize_with = "present")]
    module_export: Option<ModuleExportSelector>,
    #[serde(default, deserialize_with = "present")]
    function: Option<FunctionSelector>,
    when_arguments: Option<ArgumentConditions>,
}

impl TryFrom<TargetFields> for Target {
    type Error = String;

    fn try_from(fields: TargetFields) -> Result<Self, String> {
        let selectors = [
            fields.global.map(|global| {
                Self::Global(GlobalTarget {
                    global,
                    when_arguments: None,
                })
            }),
            fields.exact.map(|exact| {
                Self::Exact(ExactTarget {
                    exact,
                    when_arguments: None,
                })
            }),
            fields.terminal.map(|terminal| {
                Self::Terminal(TerminalTarget {
                    terminal,
                    when_arguments: None,
                })
            }),
            fields.module_export.map(|module_export| {
                Self::ModuleExport(ModuleExportTarget {
                    module_export,
                    when_arguments: None,
                })
            }),
            fields.function.map(|function| {
                Self::Function(FunctionTarget {
                    function,
                    when_arguments: None,
                })
            }),
        ];
        let mut target = exactly_one(selectors, TARGET_SHAPES)?;
        *target.arguments_mut() = fields.when_arguments;
        Ok(target)
    }
}

impl Target {
    fn arguments_mut(&mut self) -> &mut Option<ArgumentConditions> {
        match self {
            Self::Global(target) => &mut target.when_arguments,
            Self::Exact(target) => &mut target.when_arguments,
            Self::Terminal(target) => &mut target.when_arguments,
            Self::ModuleExport(target) => &mut target.when_arguments,
            Self::Function(target) => &mut target.when_arguments,
        }
    }
}
