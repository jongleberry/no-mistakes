use crate::job_timeouts::{compile_options, Options, RULE_ID};
use crate::rules::host::ActionsRuleHost;
use anyhow::{Context, Result};
use no_mistakes_rule_kernel::allow_shrink::{
    applications_in, numeric_allow_shrink_violations, read_base_files, AllowShrinkViolation,
    BaseMatch, HeadApplication, Matcher,
};
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rule_kernel::paths::relative_slash_path;
use std::collections::BTreeMap;

pub(super) fn findings(host: &impl ActionsRuleHost) -> Result<Vec<RuleFinding>> {
    let applications = host.rule_applications(RULE_ID);
    // An application that does not opt in never reads the base.
    let options: Vec<Option<Options>> = applications
        .iter()
        .map(|rule| {
            rule.try_rule_options::<Options>()
                .ok()
                .filter(|options| options.allow_only_shrinks)
        })
        .collect();
    if options.iter().all(Option::is_none) {
        return Ok(Vec::new());
    }
    let base_ref = host.allow_shrink_base().context(missing_base())?;
    let explicit = host.explicit_config_path();
    let mut files =
        read_base_files(host.root(), base_ref, explicit).with_context(|| unreadable(base_ref))?;
    if let Some(path) = explicit {
        // Name the base file the way the head side does, so positions compare.
        let name = relative_slash_path(host.root(), path);
        files.iter_mut().for_each(|file| file.path = name.clone());
    }
    let base = applications_in(&files, RULE_ID, explicit.is_some())?;
    let origins = host.rule_application_origins(RULE_ID);
    let mut matcher = Matcher::default();
    let mut findings = Vec::new();
    let mut sources: BTreeMap<std::path::PathBuf, std::sync::Arc<str>> = BTreeMap::new();
    let mut targeted = options.into_iter();
    for origin in origins {
        let file = relative_slash_path(host.root(), &origin.file);
        // Every enabled head row claims its base counterpart, opted in, targeted or
        // not, so a later row with a repeated name cannot take one that is not its own.
        let found = matcher.find(
            &base,
            HeadApplication {
                name: origin.name.as_deref(),
                file: &file,
                ordinal: origin.ordinal,
            },
        );
        if !origin.targeted {
            continue;
        }
        let Some(options) = targeted.next().flatten() else {
            continue;
        };
        let default_max = options
            .max_minutes
            .context(format!("{RULE_ID}: allowOnlyShrinks requires maxMinutes"))?;
        let (candidates, unmatched) = match found {
            BaseMatch::Found(app) => (vec![base_map(Some(&app.options))?], None),
            BaseMatch::Ambiguous(apps) => (
                apps.iter()
                    .map(|app| base_map(Some(&app.options)))
                    .collect::<Result<Vec<_>>>()?,
                None,
            ),
            BaseMatch::New { reason } => (vec![BTreeMap::new()], Some(reason)),
        };
        if !sources.contains_key(&origin.file) {
            let source = host
                .read_path(&origin.file)
                .with_context(|| format!("{RULE_ID}: cannot read {file}"))?;
            sources.insert(origin.file.clone(), source);
        }
        let source = &sources[&origin.file];
        let head = compile_options(options, None).allow;
        let mut violations = Vec::new();
        for base_entries in &candidates {
            for violation in numeric_allow_shrink_violations(base_entries, &head, default_max) {
                if !violations.contains(&violation) {
                    violations.push(violation);
                }
            }
        }
        for violation in &violations {
            findings.push(finding(&file, source, violation, unmatched.as_deref()));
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

fn finding(
    file: &str,
    source: &str,
    violation: &AllowShrinkViolation,
    unmatched: Option<&str>,
) -> RuleFinding {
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
        message: message(violation, unmatched),
        import: None,
        target: Some(key.clone()),
    }
}

fn message(violation: &AllowShrinkViolation, unmatched: Option<&str>) -> String {
    let fix = "lower the limit, or justify the increase in a reviewed change";
    let why = unmatched
        .map(|reason| format!(" (reported as new because {reason})"))
        .unwrap_or_default();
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
            "allow entry `{key}` is new at maxMinutes {minutes}, above the default of {default_max}{why}; {fix}"
        ),
        AllowShrinkViolation::NewAboveDefault {
            key,
            to: None,
            default_max,
        } => format!(
            "allow entry `{key}` is new and exempt from the default of {default_max}{why}; {fix}"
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
