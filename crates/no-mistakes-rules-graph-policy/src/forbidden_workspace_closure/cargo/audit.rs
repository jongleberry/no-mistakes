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
    let mut stale = Vec::new();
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
        let mut report = |about, message| out.push(finding(root, &member.path, about, message));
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
                    format!(
                        "{name} has an unapproved direct {kind} workspace dependency on {dep}."
                    ),
                );
            }
            if policy.check_stale {
                // The config holds the entries of every member, so the target names the member too.
                stale.extend(allowed.difference(&actual).map(|dep| {
                    scan::config_finding_about(
                        input.anchor,
                        input
                            .anchor
                            .nested_value_line(&["cargo", "allow", name, kind], dep),
                        format!("stale {kind} permission: {name} -> {dep}"),
                        &format!("remove stale {kind} permission for {name} -> {dep}"),
                    )
                }));
            }
        }
    }
    if policy.check_stale {
        for name in policy.allow.keys().filter(|n| !ws.members.contains_key(*n)) {
            out.push(scan::config_finding_about(
                input.anchor,
                input.anchor.nested_key_line(&["cargo", "allow", name]),
                format!("stale permissions: {name}"),
                &format!("remove stale Cargo permissions for {name}"),
            ));
        }
    }
    out.append(&mut stale);
}
