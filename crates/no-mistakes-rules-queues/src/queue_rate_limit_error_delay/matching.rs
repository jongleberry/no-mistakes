use super::options::Target;
use crate::call_graph::{CallSiteView, KnownTargetRef};
use no_mistakes_ts_facts::extract::ImportedBinding;
pub struct SiteTargetClassification<'a> {
    pub matched: Vec<&'a Target>,
    pub has_unconfigured: bool,
}

pub fn classify<C: Copy>(
    targets: &[Target],
    candidates: impl Iterator<Item = C>,
    matches: impl Fn(&Target, C) -> bool,
) -> SiteTargetClassification<'_> {
    let mut matched_flags = vec![false; targets.len()];
    let mut has_unconfigured = false;
    for candidate in candidates {
        let mut candidate_matched = false;
        for (index, target) in targets.iter().enumerate() {
            if matches(target, candidate) {
                matched_flags[index] = true;
                candidate_matched = true;
            }
        }
        if !candidate_matched {
            has_unconfigured = true;
        }
    }
    let matching_target = targets
        .iter()
        .enumerate()
        .filter_map(|(index, target)| matched_flags[index].then_some(target))
        .collect();
    SiteTargetClassification {
        matched: matching_target,
        has_unconfigured,
    }
}

pub(super) fn candidate_targets<'a>(
    targets: &'a [Target],
    callee: &str,
    imports: &[ImportedBinding],
) -> Vec<&'a Target> {
    let terminal = callee_terminal(callee);
    let imported = imported_terminal(imports, callee);
    targets
        .iter()
        .filter(|target| {
            let name = Some(target.terminal_name());
            terminal == name || imported == name
        })
        .collect()
}

fn imported_terminal<'a>(imports: &'a [ImportedBinding], callee: &str) -> Option<&'a str> {
    imports
        .iter()
        .find(|binding| !binding.is_type_only && binding.local == callee)
        .and_then(|binding| callee_terminal(&binding.imported))
}

fn callee_terminal(callee: &str) -> Option<&str> {
    let tail = callee.rsplit('.').next().unwrap_or(callee).trim();
    (!tail.is_empty()).then_some(tail)
}

/// Returns `true` when any candidate targets a local module specifier without a resolved repo target.
pub fn has_local_value_export_target<S: CallSiteView>(site: &S) -> bool {
    site.targets().any(|candidate| {
        matches!(
            candidate.target,
            KnownTargetRef::ModuleExport {
                specifier,
                repository_target: None,
                ..
            } if specifier.starts_with(['.', '/', '#'])
        )
    })
}
