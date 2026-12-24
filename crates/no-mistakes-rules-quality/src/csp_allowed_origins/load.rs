use super::extract::is_static_csp_policy_string;
use super::findings::{DeferredPart, DeferredPolicy, DeferredPolicyArray};
use super::finite::combine_concat;
use super::CspFacts;
use super::{CspPolicySet, RULE_ID};
use anyhow::Result;
use no_mistakes_rule_kernel::input_failure::CheckInputFailure;
use no_mistakes_rule_kernel::paths::relative_slash_path;
use no_mistakes_rule_kernel::source_access::RuleSources;
use std::path::{Path, PathBuf};

#[derive(Default)]
pub(super) struct LoadedPolicy {
    pub(super) policy: CspPolicySet,
    pub(super) unanalyzable: Vec<(String, usize)>,
}

pub(super) fn load_policy(
    root: &Path,
    csp_files: &[PathBuf],
    facts: &impl CspFacts,
    sources: &impl RuleSources,
) -> Result<LoadedPolicy> {
    let mut loaded = LoadedPolicy::default();
    for path in csp_files {
        let file = relative_slash_path(root, path);
        let (parsed, unanalyzable_lines) = if facts.is_indexable(path) {
            let Some(file_facts) = facts.get(path) else {
                anyhow::bail!("{RULE_ID}: missing prepared facts for CSP file {file}");
            };
            if let Some(message) = file_facts.parse_error {
                return Err(csp_input_error(
                    Some(PathBuf::from(&file)),
                    format!("{message}. Repair the CSP file so {RULE_ID} can read its directives."),
                ));
            }
            let origins = file_facts.origins;
            let mut strings = origins.csp_strings.clone();
            let mut unanalyzable = origins.csp_unanalyzable.clone();
            for deferred in &origins.deferred_policies {
                match expand_deferred(deferred, facts) {
                    Some(texts) => strings.extend(texts),
                    None => unanalyzable.push(deferred.line),
                }
            }
            for arr in &origins.deferred_policy_arrays {
                expand_deferred_array(arr, facts, &mut strings, &mut unanalyzable);
            }
            let mut parsed = CspPolicySet::parse_from_strings(&strings);
            if origins.csp_report_only > 0 {
                parsed.note_report_only();
            }
            (parsed, unanalyzable)
        } else {
            let text = sources.read_source_path(path).map_err(|err| {
                    csp_input_error(
                        Some(PathBuf::from(&file)),
                        format!("failed to read CSP file '{file}': {err}. Provide an existing path in options.cspFiles."),
                    )
                })?;
            (CspPolicySet::parse_file(path, &text), Vec::new())
        };
        if parsed.is_empty() && unanalyzable_lines.is_empty() {
            let message = if parsed.left_out_report_only() {
                format!("{RULE_ID}: {file} holds no static policy that browsers enforce, only Content-Security-Policy-Report-Only policies. If another file declares the enforced Content-Security-Policy, list that file in options.cspFiles instead. If {file} sets it from a variable, write its directives there as static text.")
            } else {
                format!("{RULE_ID}: no static CSP directives found in {file}. Declare static directives such as default-src or img-src.")
            };
            return Err(csp_input_error(Some(PathBuf::from(&file)), message));
        }
        for line in unanalyzable_lines {
            loaded.unanalyzable.push((file.clone(), line));
        }
        loaded.policy.extend(parsed);
    }
    Ok(loaded)
}

fn expand_deferred(policy: &DeferredPolicy, facts: &impl CspFacts) -> Option<Vec<String>> {
    let acc = expand_parts(&policy.parts, facts)?;
    let any_policy = acc.iter().any(|text| is_static_csp_policy_string(text));
    let any_non_policy = acc.iter().any(|text| !is_static_csp_policy_string(text));
    if (policy.require_policy && (acc.is_empty() || any_non_policy))
        || (any_policy && any_non_policy)
    {
        return None;
    }
    Some(if any_policy { acc } else { Vec::new() })
}

fn expand_deferred_array(
    arr: &DeferredPolicyArray,
    facts: &impl CspFacts,
    strings: &mut Vec<String>,
    unanalyzable: &mut Vec<usize>,
) {
    let expanded: Vec<Option<Vec<String>>> = arr
        .deferred_elements
        .iter()
        .map(|parts| expand_parts(parts, facts))
        .collect();
    let any_policy = expanded
        .iter()
        .flatten()
        .flatten()
        .any(|text| is_static_csp_policy_string(text));
    if !any_policy {
        return;
    }
    if arr.has_unknown {
        unanalyzable.push(arr.line);
        return;
    }
    let mut collected = Vec::new();
    for item in expanded {
        let Some(texts) = item else {
            unanalyzable.push(arr.line);
            return;
        };
        if texts.is_empty() || texts.iter().any(|t| !is_static_csp_policy_string(t)) {
            unanalyzable.push(arr.line);
            return;
        }
        collected.extend(texts);
    }
    strings.extend(collected);
}

fn expand_parts(parts: &[DeferredPart], facts: &impl CspFacts) -> Option<Vec<String>> {
    let mut acc = vec![String::new()];
    for part in parts {
        let next = match part {
            DeferredPart::Text(text) => vec![text.clone()],
            DeferredPart::Finite { expr, nonce_slot } => match expr.expand(facts) {
                Some(values) => values,
                None if *nonce_slot => vec!["placeholder".to_owned()],
                None => return None,
            },
            DeferredPart::Origins {
                module,
                export_name,
                separator,
            } => {
                let strings = facts
                    .get(module)?
                    .origins
                    .const_string_exports
                    .get(export_name)?;
                vec![strings.join(separator)]
            }
        };
        acc = combine_concat(&acc, &next)?;
    }
    Some(acc)
}

fn csp_input_error(file: Option<PathBuf>, message: String) -> anyhow::Error {
    CheckInputFailure {
        file,
        property: Some("cspFiles".into()),
        message,
    }
    .into()
}
