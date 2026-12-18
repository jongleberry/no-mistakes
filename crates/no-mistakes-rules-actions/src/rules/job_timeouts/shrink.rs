use crate::job_timeouts::Options;
use crate::rules::host::ActionsRuleHost;
use anyhow::{Context, Result};
use no_mistakes_rule_kernel::allow_shrink::{
    enabled_rule_options, numeric_allow_shrink_violations, read_config_at_merge_base,
    AllowShrinkViolation,
};
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rule_kernel::paths::relative_slash_path;
use std::collections::BTreeMap;
use std::fs;

use crate::job_timeouts::{compile_options, RULE_ID};

pub(super) fn findings(host: &impl ActionsRuleHost) -> Result<Vec<RuleFinding>> {
    // Decide from the prepared applications before touching the config file:
    // a fragment-only config is a bare list of rows, and a run that does not
    // opt in must not read or parse it.
    let shrinks = host.rule_applications(RULE_ID).iter().any(|rule| {
        rule.try_rule_options::<Options>()
            .is_ok_and(|options| options.allow_only_shrinks)
    });
    if !shrinks {
        return Ok(Vec::new());
    }
    let Some(config_path) = host.loaded_config_path() else {
        return Err(anyhow::anyhow!(unreadable(
            "the loaded config path is missing"
        )));
    };
    let source = fs::read_to_string(config_path)
        .with_context(|| unreadable(&config_path.display().to_string()))?;
    // Same document order as the merge-base file, including applications that
    // have no effective target. Filtering those out here would shift indexes.
    let head_options = enabled_rule_options(&source, config_path, RULE_ID)?;
    let parsed: Vec<Options> = head_options
        .iter()
        .map(|value| {
            serde_yaml::from_value(value.clone()).with_context(|| {
                format!("{RULE_ID}: cannot read allow entries from the loaded config")
            })
        })
        .collect::<Result<_>>()?;
    if parsed.iter().all(|options| !options.allow_only_shrinks) {
        return Ok(Vec::new());
    }
    let base_ref = host.allow_shrink_base().context(missing_base())?;
    let document = read_config_at_merge_base(host.root(), config_path, base_ref)
        .with_context(|| unreadable(&config_path.display().to_string()))?;
    let base_options = enabled_rule_options(&document, config_path, RULE_ID)?;
    let file = relative_slash_path(host.root(), config_path);
    let mut findings = Vec::new();
    for (index, options) in parsed.into_iter().enumerate() {
        if !options.allow_only_shrinks {
            continue;
        }
        let default_max = options
            .max_minutes
            .context(format!("{RULE_ID}: allowOnlyShrinks requires maxMinutes"))?;
        let base = base_map(base_options.get(index))?;
        let head = compile_options(options, None).allow;
        for violation in numeric_allow_shrink_violations(&base, &head, default_max) {
            findings.push(finding(&file, &source, &violation));
        }
    }
    Ok(findings)
}

fn base_map(options: Option<&serde_yaml::Value>) -> Result<BTreeMap<String, Option<u64>>> {
    let Some(options) = options.filter(|value| !value.is_null()) else {
        return Ok(BTreeMap::new());
    };
    let parsed: Options = serde_yaml::from_value(options.clone())
        .with_context(|| format!("{RULE_ID}: cannot read allow entries from the base config"))?;
    Ok(compile_options(parsed, None).allow)
}

fn finding(file: &str, source: &str, violation: &AllowShrinkViolation) -> RuleFinding {
    let key = match violation {
        AllowShrinkViolation::Raised { key, .. }
        | AllowShrinkViolation::NewAboveDefault { key, .. } => key,
    };
    RuleFinding {
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
        rule: RULE_ID.to_string(),
        file: file.to_string(),
        line: line_of(source, key),
        message: message(violation),
        import: None,
        target: Some(key.clone()),
    }
}

fn message(violation: &AllowShrinkViolation) -> String {
    let fix = "lower the limit, or justify the increase in a reviewed change";
    match violation {
        AllowShrinkViolation::Raised { key, from, to } => format!(
            "allow entry `{key}` raised maxMinutes from {} to {}; {fix}",
            ceiling(*from),
            ceiling(*to)
        ),
        AllowShrinkViolation::NewAboveDefault {
            key,
            to: Some(minutes),
            default_max,
        } => format!(
            "allow entry `{key}` is new at maxMinutes {minutes}, above the default of {default_max}; {fix}"
        ),
        AllowShrinkViolation::NewAboveDefault {
            key,
            to: None,
            default_max,
        } => format!(
            "allow entry `{key}` is new and exempt from the default of {default_max}; {fix}"
        ),
    }
}

fn ceiling(value: Option<u64>) -> String {
    match value {
        Some(minutes) => minutes.to_string(),
        None => "an exemption".to_string(),
    }
}

fn line_of(source: &str, job: &str) -> usize {
    source
        .lines()
        .position(|line| line.contains(job))
        .map(|index| index + 1)
        .unwrap_or(1)
}

fn missing_base() -> String {
    format!("{RULE_ID}: allowOnlyShrinks requires check --base <ref> so the allow list can be compared with the merge base")
}

fn unreadable(detail: &str) -> String {
    format!("{RULE_ID}: cannot read the base config ({detail})")
}

#[cfg(test)]
mod tests;
