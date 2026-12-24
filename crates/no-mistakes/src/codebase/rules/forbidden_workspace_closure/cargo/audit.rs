use super::{finding, manifest, scan, Names, Policy};
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::Path;

pub(super) fn audit(
    root: &Path,
    ws: &manifest::Workspace,
    policy: &Policy,
    input: &scan::ScanInput<'_>,
    out: &mut Vec<RuleFinding>,
) {
    for (name, member) in &ws.members {
        if !input.source_filter.is_match(&member.path) {
            continue;
        }
        let Some(allow) = policy.allow.get(name) else {
            if policy.require_classification {
                out.push(finding(
                    root,
                    &member.path,
                    "unclassified member".to_string(),
                    format!("Unclassified Cargo member '{name}'. Add an allow entry."),
                ));
            }
            continue;
        };
        let mut report =
            |about, message| out.push(finding(root, &member.path, about, message));
        for (kind, allowed) in [
            ("normal", &allow.normal),
            ("build", &allow.build),
            ("dev", &allow.dev),
        ] {
            let actual: Names = member
                .edges
                .iter()
                .filter(|e| e.kind == kind && ws.local(e))
                .map(|e| e.name.clone())
                .collect();
            for dep in actual.difference(allowed) {
                report(
                    format!("unapproved {kind} dependency: {dep}"),
                    format!("{name} has an unapproved direct {kind} workspace dependency on {dep}."),
                );
            }
            if policy.check_stale {
                for dep in allowed.difference(&actual) {
                    report(
                        format!("stale {kind} permission: {dep}"),
                        format!("Remove stale {kind} permission for {name} -> {dep}."),
                    );
                }
            }
        }
    }
    if policy.check_stale {
        for name in policy.allow.keys().filter(|n| !ws.members.contains_key(*n)) {
            out.push(scan::config_finding_about(
                input.anchor,
                input.anchor.option_line("cargo"),
                format!("stale permissions: {name}"),
                &format!("remove stale Cargo permissions for {name}"),
            ));
        }
    }
}
