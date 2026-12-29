use super::{Comparison, Options, PATH_REGEX_CAPTURE, RULE_ID, TS_CALL_FIRST_STRING_ARGUMENT};
use crate::config::analysis_policy::Effort;
use crate::validate_options::{invalid, option};
use anyhow::{ensure, Result};

const SET_KINDS: &[&str] = &[
    "ts-literal-union",
    "ts-const-object-values",
    "ts-string-union",
    "ts-const-object-keys",
    "ts-const-object-property",
    "ts-array-literal",
    "ts-const-array-property",
    TS_CALL_FIRST_STRING_ARGUMENT,
    "yaml-sequence",
    "yaml-string-selector",
    "markdown-table-code-cells",
    "sql-enum",
    PATH_REGEX_CAPTURE,
];
const COMPARISON_MODES: &[&str] = &["equal-set", "glob-coverage", "mention"];

impl Options {
    pub fn validate(&self) -> Result<()> {
        for (index, spec) in self.sets.iter().enumerate() {
            if spec.ignore_undefined {
                ensure!(
                    spec.kind == "ts-literal-union" && !spec.property.trim().is_empty(),
                    "{RULE_ID}: sets[{index}] requires ts-literal-union with property for ignoreUndefined"
                );
            }
            if spec.ignore_null || spec.variant.is_some() {
                ensure!(
                    spec.kind == "ts-literal-union" && !spec.property.trim().is_empty(),
                    "{RULE_ID}: sets[{index}] requires ts-literal-union with property for ignoreNull or variant"
                );
            }
            if spec
                .literal_key()
                .is_some_and(|key| key.module_level_only())
            {
                ensure!(
                    !spec.target.trim().is_empty() && !spec.file.trim().is_empty(),
                    "{RULE_ID}: sets[{index}] requires a file and target for {}",
                    spec.kind
                );
            }
            ensure!(
                !spec.name.trim().is_empty(),
                "{RULE_ID}: sets[{index}].name is required and must not be empty"
            );
            ensure!(
                !spec.kind.trim().is_empty(),
                "{RULE_ID}: sets[{index}].kind is required and must not be empty"
            );
        }
        for (index, comparison) in self.comparisons.iter().enumerate() {
            ensure!(
                !comparison.left.trim().is_empty(),
                "{RULE_ID}: comparisons[{index}].left is required and must not be empty"
            );
            ensure!(
                !comparison.right.trim().is_empty(),
                "{RULE_ID}: comparisons[{index}].right is required and must not be empty"
            );
            self.validate_comparison(index, comparison)?;
        }
        Ok(())
    }

    /// Low effort reports an unknown kind as an unavailable extractor instead.
    pub fn validate_kinds(&self, effort: Effort) -> Result<()> {
        if effort == Effort::Low {
            return Ok(());
        }
        for (index, spec) in self.sets.iter().enumerate() {
            if !SET_KINDS.contains(&spec.kind.as_str()) {
                let path = option("sets").index(index).key("kind");
                return Err(invalid(RULE_ID, path, unknown(&spec.kind, SET_KINDS)));
            }
        }
        Ok(())
    }

    fn validate_comparison(&self, index: usize, comparison: &Comparison) -> Result<()> {
        let at = |key: &str| option("comparisons").index(index).key(key);
        for (key, name) in [("left", &comparison.left), ("right", &comparison.right)] {
            if !self.sets.iter().any(|spec| spec.name == *name) {
                let names: Vec<_> = self.sets.iter().map(|spec| spec.name.as_str()).collect();
                let detail = format!("no set is named `{name}`; {}", expected(&names));
                return Err(invalid(RULE_ID, at(key), detail));
            }
        }
        let mode = comparison.mode.as_str();
        if !mode.is_empty() && !COMPARISON_MODES.contains(&mode) {
            let detail = unknown(mode, COMPARISON_MODES);
            return Err(invalid(RULE_ID, at("mode"), detail));
        }
        Ok(())
    }
}

fn unknown(value: &str, allowed: &[&str]) -> String {
    format!("unknown value `{value}`; {}", expected(allowed))
}

fn expected(allowed: &[&str]) -> String {
    if allowed.is_empty() {
        return "`options.sets` is empty".to_string();
    }
    format!("expected one of `{}`", allowed.join("`, `"))
}
