use super::{scan, traversal::Traversal, Dependency, PackageNode, RULE_ID};
use crate::codebase::ts_source::{relative_slash_path, SourceStore};
use anyhow::{anyhow, ensure, Result};
use no_mistakes_rule_kernel::finding::RuleFinding;
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
mod closure;
mod edges;
mod git;
mod locked;
mod manifest;
mod registry;

type Names = BTreeSet<String>;
type Nodes = BTreeMap<String, PackageNode>;
type CacheEntry = Result<Arc<manifest::Workspace>, String>;
type CacheKey = (PathBuf, Vec<PathBuf>);
#[derive(Default)]
pub(super) struct Cache(dashmap::DashMap<CacheKey, CacheEntry, rustc_hash::FxBuildHasher>);

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct Policy {
    manifest: PathBuf,
    #[serde(default)]
    features: Names,
    #[serde(default)]
    allow: BTreeMap<String, Permissions>,
    #[serde(default)]
    require_classification: bool,
    #[serde(default)]
    check_stale: bool,
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Permissions {
    normal: Names,
    build: Names,
    dev: Names,
}

pub(super) fn check(
    root: &Path,
    roots: &[PathBuf],
    files: &[PathBuf],
    policy: &Policy,
    input: &scan::ScanInput<'_>,
) -> Vec<RuleFinding> {
    let mut findings = Vec::new();
    if let Err(error) = run(root, roots, files, policy, input, &mut findings) {
        findings.push(scan::config_finding(
            input.anchor,
            input.anchor.option_line("cargo"),
            &format!("incomplete Cargo closure: {error}"),
        ));
    }
    findings.sort();
    findings.dedup();
    findings
}

fn run(
    root: &Path,
    roots: &[PathBuf],
    files: &[PathBuf],
    policy: &Policy,
    input: &scan::ScanInput<'_>,
    out: &mut Vec<RuleFinding>,
) -> Result<()> {
    let opts = input.opts;
    ensure!(
        opts.lockfile.is_none() && opts.dependency_types.is_empty(),
        "use Cargo.toml dependency kinds and the adjacent Cargo.lock in Cargo mode"
    );
    ensure!(
        !opts.packages.is_empty() && !opts.forbidden.is_empty(),
        "configure packages and forbidden"
    );
    let path = crate::codebase::ts_resolver::normalize_path(&crate::config::resolve(
        root,
        &policy.manifest,
    ));
    ensure!(
        path.starts_with(root) && path.ends_with("Cargo.toml"),
        "expected a repository Cargo.toml"
    );
    let workspace = input
        .preparation
        .1
        .cargo
        .0
        .entry((path.clone(), roots.to_vec()))
        .or_insert_with(|| {
            manifest::load(root, &path, files, input.sources)
                .map(Arc::new)
                .map_err(|e| e.to_string())
        })
        .clone()
        .map_err(|e| anyhow!(e))?;
    let starts = closure::validated_roots(&workspace, policy, input, out);
    if !out.is_empty() {
        audit(root, &workspace, policy, input, out);
        return Ok(());
    }
    if workspace.lock.is_none() {
        out.push(scan::config_finding(input.anchor, input.anchor.option_line("cargo"),
            "incomplete Cargo closure: unreadable Cargo config"));
    }
    let forbidden = scan::build_globset(&opts.forbidden)?;
    for (start, member) in starts {
        let (nodes, errors) = closure::project(&workspace, start, &policy.features);
        for error in errors {
            out.push(finding(
                root,
                &member.path,
                format!("incomplete Cargo closure for {start}: {error}"),
            ));
        }
        let names = nodes.keys().cloned().collect();
        Traversal::new(root, &nodes, &names, &forbidden, input.source_filter, None)
            .collect_findings_for_package(start, out);
    }
    audit(root, &workspace, policy, input, out);
    Ok(())
}

fn finding(root: &Path, path: &Path, message: String) -> RuleFinding {
    RuleFinding {
        rule: RULE_ID.into(),
        file: relative_slash_path(root, path),
        line: 1,
        message,
        import: None,
        target: None,
        causes: vec![],
        uncovered_lines: vec![],
    }
}

fn audit(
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
                    format!("Unclassified Cargo member '{name}'. Add an allow entry."),
                ));
            }
            continue;
        };
        let mut report = |message| out.push(finding(root, &member.path, message));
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
                report(format!(
                    "{name} has an unapproved direct {kind} workspace dependency on {dep}."
                ));
            }
            if policy.check_stale {
                stale.extend(allowed.difference(&actual).map(|dep| {
                    let line = input
                        .anchor
                        .nested_value_line(&["cargo", "allow", name, kind], dep);
                    let message =
                        format!("remove stale {kind} permission for {name} -> {dep}");
                    scan::config_finding(input.anchor, line, &message)
                }));
            }
        }
    }
    if policy.check_stale {
        for name in policy.allow.keys().filter(|n| !ws.members.contains_key(*n)) {
            out.push(scan::config_finding(
                input.anchor,
                input.anchor.nested_key_line(&["cargo", "allow", name]),
                &format!("remove stale Cargo permissions for {name}"),
            ));
        }
    }
    out.append(&mut stale);
}
