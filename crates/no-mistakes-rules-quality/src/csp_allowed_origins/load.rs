use super::CspFacts;
use super::{CspPolicySet, RULE_ID};
use anyhow::Result;
use no_mistakes_rule_kernel::input_failure::CheckInputFailure;
use no_mistakes_rule_kernel::paths::relative_slash_path;
use no_mistakes_rule_kernel::source_access::RuleSources;
use std::path::{Path, PathBuf};

mod module;
use module::read_module;
pub(super) use module::Unread;

#[derive(Default)]
pub(super) struct LoadedPolicy {
    pub(super) policy: CspPolicySet,
    pub(super) unanalyzable: Vec<(String, Unread)>,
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
            read_module(file_facts.origins, facts)
        } else {
            let text = sources.read_source_path(path).map_err(|err| {
                    csp_input_error(
                        Some(PathBuf::from(&file)),
                        format!("failed to read CSP file '{file}': {err}. Provide an existing path in options.cspFiles."),
                    )
                })?;
            let parsed = CspPolicySet::parse_file(path, &text);
            let unread = parsed.unread_value.then_some(Unread::Value(1));
            (parsed, unread.into_iter().collect())
        };
        if parsed.is_empty() && unanalyzable_lines.is_empty() {
            let message = if parsed.left_out_report_only() {
                format!("{RULE_ID}: {file} holds no static policy that browsers enforce, only Content-Security-Policy-Report-Only policies. If another file declares the enforced Content-Security-Policy, list that file in options.cspFiles instead. If {file} sets it from a variable, write its directives there as static text.")
            } else {
                format!("{RULE_ID}: no static CSP directives found in {file}. Declare static directives such as default-src or img-src.")
            };
            return Err(csp_input_error(Some(PathBuf::from(&file)), message));
        }
        for unread in unanalyzable_lines {
            loaded.unanalyzable.push((file.clone(), unread));
        }
        loaded.policy.extend(parsed);
    }
    Ok(loaded)
}

fn csp_input_error(file: Option<PathBuf>, message: String) -> anyhow::Error {
    CheckInputFailure {
        file,
        property: Some("cspFiles".into()),
        message,
    }
    .into()
}
