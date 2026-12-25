use super::workspace;
use super::{Manifest, WorkspaceInputs};
use super::{Options, RULE_ID};
use anyhow::Result;
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rule_kernel::paths::relative_slash_path;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

pub(super) struct CheckContext<'a> {
    pub(super) root: &'a Path,
    pub(super) opts: &'a Options,
    pub(super) manifests: &'a [Manifest],
    pub(super) by_name: &'a BTreeMap<String, Vec<&'a Manifest>>,
    pub(super) fields: &'a [&'a str],
    pub(super) sources: &'a dyn WorkspaceInputs,
}

pub(super) fn check_manifest(
    context: &CheckContext,
    manifest: &Manifest,
    findings: &mut Vec<RuleFinding>,
) -> Result<()> {
    let file = relative_slash_path(context.root, &manifest.path);
    let line = context.sources.line(&manifest.path);
    let target_dirs = match targets(context, manifest) {
        Ok(target_dirs) => target_dirs,
        Err(name) => {
            findings.push(finding(&file, line, format!("no unique package.json target: {name}"), format!("{file}: dependency `{name}` matches a configured prefix but has no unique visible package.json target")));
            return Ok(());
        }
    };
    let entries = context.sources.entries(&manifest.path);
    if let Some(entry) = wildcard_entry(context, &manifest.dir, &entries)? {
        let line = context.sources.entry_line(&manifest.path, entry);
        findings.push(finding(&file, line, format!("wildcard workspace entry: {entry}"), format!("{file}: workspace entry `{entry}` uses a wildcard for a configured dependency package; use its explicit relative path")));
        return Ok(());
    }
    let expected: BTreeSet<_> = target_dirs
        .values()
        .map(|dir| workspace::relative_from(&manifest.dir, dir))
        .collect();
    let declared = declared_paths(context.opts, context.manifests, &manifest.dir);
    let actual: BTreeSet<_> = entries
        .iter()
        .filter(|entry| declared.contains(entry.as_str()))
        .cloned()
        .collect();
    report_difference(
        &file,
        line,
        &actual,
        &expected,
        "missing nested workspace entries",
        findings,
    );
    // The finding lists every unused entry. The first one gives the line.
    let line = actual.difference(&expected).next().map_or(line, |entry| {
        context.sources.entry_line(&manifest.path, entry)
    });
    report_difference(
        &file,
        line,
        &expected,
        &actual,
        "unused nested workspace entries",
        findings,
    );
    Ok(())
}

fn targets(
    context: &CheckContext,
    manifest: &Manifest,
) -> Result<BTreeMap<String, std::path::PathBuf>, String> {
    let used = context
        .manifests
        .iter()
        .filter(|candidate| candidate.dir.starts_with(&manifest.dir))
        .flat_map(|candidate| {
            context.sources.matching_dependencies(
                candidate,
                &context.opts.dependency_name_prefixes,
                context.fields,
            )
        })
        .collect::<BTreeSet<_>>();
    used.iter()
        .map(
            |name| match context.by_name.get(name).filter(|items| items.len() == 1) {
                Some(items) => Ok((name.clone(), items[0].dir.clone())),
                None => Err(name.clone()),
            },
        )
        .collect()
}

fn declared_paths(opts: &Options, manifests: &[Manifest], root: &Path) -> BTreeSet<String> {
    manifests
        .iter()
        .filter(|candidate| {
            candidate.name.as_ref().is_some_and(|name| {
                opts.dependency_name_prefixes
                    .iter()
                    .any(|prefix| name.starts_with(prefix))
            })
        })
        .map(|candidate| workspace::relative_from(root, &candidate.dir))
        .collect()
}

fn wildcard_entry<'a>(
    context: &CheckContext,
    root: &Path,
    entries: &'a [String],
) -> Result<Option<&'a str>> {
    for entry in entries
        .iter()
        .filter(|entry| workspace::contains_wildcard(entry))
    {
        let targets = context.manifests.iter().filter_map(|candidate| {
            candidate
                .name
                .as_ref()
                .filter(|name| {
                    context
                        .opts
                        .dependency_name_prefixes
                        .iter()
                        .any(|prefix| name.starts_with(prefix))
                })
                .map(|_| &candidate.dir)
        });
        if workspace::wildcard_targets_dependency(root, entry, targets)? {
            return Ok(Some(entry));
        }
    }
    Ok(None)
}

fn report_difference(
    file: &str,
    line: usize,
    left: &BTreeSet<String>,
    right: &BTreeSet<String>,
    label: &str,
    findings: &mut Vec<RuleFinding>,
) {
    let entries: Vec<_> = right.difference(left).cloned().collect();
    if !entries.is_empty() {
        let about = format!("{label}: {}", entries.join(", "));
        let message = format!("{file}: {about}");
        findings.push(finding(file, line, about, message));
    }
}

/// `about` keeps two findings on the `workspaces` line apart.
pub(super) fn finding(file: &str, line: usize, about: String, message: String) -> RuleFinding {
    RuleFinding {
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
        rule: RULE_ID.to_string(),
        file: file.to_string(),
        line,
        message,
        import: None,
        target: Some(about),
    }
}
