pub fn account_for_test(
    root: &std::path::Path,
    sources: &crate::codebase::ts_source::SourceStore,
    pre_suppressed: Vec<crate::codebase::rules::SuppressedFinding>,
    advisories: &mut Vec<crate::codebase::rules::RuleFinding>,
) -> Vec<crate::codebase::rules::SuppressedFinding> {
    use super::{apply_if_requested, Inputs};
    let accounting = apply_if_requested(
        true,
        Inputs {
            pre_suppressed,
            root,
            sources,
            react: &mut Vec::new(),
            react_suppression_targets: None,
            queues: &mut Vec::new(),
            rules: &mut Vec::new(),
            rule_suppression_sources: &[],
            filesystem: &mut Vec::new(),
            integration: &mut Vec::new(),
            codebase: &mut Vec::new(),
            advisories,
        },
    );
    accounting.suppressed
}
