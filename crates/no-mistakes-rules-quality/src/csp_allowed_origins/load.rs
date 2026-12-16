use super::findings::{DeferredPart, DeferredPolicy};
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
                    Some(text) => strings.push(text),
                    None => unanalyzable.push(deferred.line),
                }
            }
            (CspPolicySet::parse_from_strings(&strings), unanalyzable)
        } else {
            let text = sources.read_source_path(path).map_err(|err| {
                    csp_input_error(
                        Some(PathBuf::from(&file)),
                        format!("failed to read CSP file '{file}': {err}. Provide an existing path in options.cspFiles."),
                    )
                })?;
            (CspPolicySet::parse_from_text(&text), Vec::new())
        };
        if parsed.is_empty() && unanalyzable_lines.is_empty() {
            return Err(csp_input_error(
                Some(PathBuf::from(&file)),
                format!("{RULE_ID}: no static CSP directives found in {file}. Declare static directives such as default-src or img-src."),
            ));
        }
        for line in unanalyzable_lines {
            loaded.unanalyzable.push((file.clone(), line));
        }
        loaded.policy.extend(parsed);
    }
    Ok(loaded)
}

fn expand_deferred(policy: &DeferredPolicy, facts: &impl CspFacts) -> Option<String> {
    let mut out = String::new();
    for part in &policy.parts {
        match part {
            DeferredPart::Text(text) => out.push_str(text),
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
                out.push_str(&strings.join(separator));
            }
        }
    }
    Some(out)
}

fn csp_input_error(file: Option<PathBuf>, message: String) -> anyhow::Error {
    CheckInputFailure {
        file,
        property: Some("cspFiles".into()),
        message,
    }
    .into()
}
