mod edges;
mod scc;

use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rule_kernel::source_access::RuleSources;
use no_mistakes_rule_kernel::validate_options::{invalid, option, ConfigPath};
use crate::codebase::package_deps::ALL_DEPENDENCY_FIELDS;
use crate::codebase::ts_source::relative_slash_path;
use crate::codebase::workspaces;
use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};

pub const RULE_ID: &str = "workspace-package-cycles";

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(crate) struct Options {
    pub(crate) dependency_types: Vec<String>,
    pub(crate) allowlist: Vec<String>,
}

impl Options {
    pub(super) fn validate(&self) -> Result<()> {
        for (index, field) in self.dependency_types.iter().enumerate() {
            if !ALL_DEPENDENCY_FIELDS.contains(&field.as_str()) {
                let detail = format!(
                    "unknown value `{field}`; expected one of `{}`",
                    ALL_DEPENDENCY_FIELDS.join("`, `")
                );
                return Err(invalid(
                    RULE_ID,
                    option("dependencyTypes").index(index),
                    detail,
                ));
            }
        }
        Ok(())
    }
}

pub(crate) fn check_with_files(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
) -> Result<Vec<RuleFinding>> {
    let sources = super::source_store_for_files(all_files);
    check_with_files_and_sources(root, config, all_files, &sources)
}

pub(crate) fn check_with_files_and_sources(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
    sources: &crate::codebase::ts_source::SourceStore,
) -> Result<Vec<RuleFinding>> {
    super::selected_files::run_parallel_rule_applications(config, RULE_ID, &|rule| {
        let opts: Options = rule.try_rule_options()?;
        opts.validate()?;
        let files = super::selected_files::selected_rule_files(root, config, rule, all_files)?;
        let workspace = workspaces::load_from_source_store(root, sources)?;
        let mut findings = scan_workspace(root, &opts, &workspace, sources);
        if opts.allowlist.is_empty() {
            return Ok(findings);
        }
        let audit = super::allow_audit::AllowAudit::new(
            root,
            config,
            rule,
            Some(sources),
            "allowlist",
            opts.allowlist.len(),
        );
        findings.retain(|finding| {
            !audit.usage.suppress(opts.allowlist.iter().map(|entry| {
                finding.target.as_ref().is_some_and(|target| {
                    scc::canonical_cycle(target) == scc::canonical_cycle(entry)
                })
            }))
        });
        let scope = super::allow_audit::CheckedScope::new(root, Some(sources), &files);
        let complete = !workspace.packages.is_empty()
            && workspace.packages.iter().all(|package| {
                let manifest = package.dir.join("package.json");
                scope.exact(&relative_slash_path(root, &manifest))
                    && sources.parse_json_path(&manifest).is_ok()
            });
        findings.extend(audit.finish(
            |index| {
                complete
                    && scc::display_cycle(&scc::canonical_cycle(&opts.allowlist[index]))
                        .iter()
                        .all(|name| {
                            workspace
                                .packages
                                .iter()
                                .any(|package| &package.name == name)
                        })
            },
            |index| opts.allowlist[index].clone(),
        ));
        Ok(findings)
    })
}

fn scan_workspace(
    root: &Path,
    opts: &Options,
    workspace: &workspaces::WorkspaceMap,
    sources: &crate::codebase::ts_source::SourceStore,
) -> Vec<RuleFinding> {
    if workspace.packages.is_empty() {
        return Vec::new();
    }

    let package_dirs: HashMap<String, PathBuf> = workspace
        .packages
        .iter()
        .map(|pkg| (pkg.name.clone(), pkg.dir.clone()))
        .collect();
    let dependency_types = dependency_types(opts);
    let graph = workspace_graph_with_sources(workspace, &dependency_types, sources);

    let mut findings = Vec::new();
    for key in scc::cycle_keys(&graph) {
        let cycle = scc::display_cycle(&key);
        let first = cycle
            .first()
            .expect("collected cycle keys always contain at least one package");
        let dir = package_dirs
            .get(first)
            .expect("cycle packages are collected from the workspace graph");
        let manifest = dir.join("package.json");
        let file = relative_slash_path(root, &manifest);
        let line = dependency_types
            .iter()
            .filter_map(|field| {
                let key = ConfigPath::default().key(*field).key(&cycle[1]);
                sources.key_line(&manifest, &key)
            })
            .min()
            .unwrap_or(1);
        findings.push(RuleFinding {
            causes: Vec::new(),
            uncovered_lines: Vec::new(),
            rule: RULE_ID.to_string(),
            file: file.clone(),
            line,
            message: format!(
                "{file}: workspace package cycle detected: {}",
                cycle.join(" -> ")
            ),
            import: None,
            target: Some(cycle.join(" -> ")),
        });
    }
    super::sort_findings::sort_by_file_and_message(&mut findings);
    findings
}

fn dependency_types(opts: &Options) -> Vec<&str> {
    if opts.dependency_types.is_empty() {
        ALL_DEPENDENCY_FIELDS.to_vec()
    } else {
        opts.dependency_types.iter().map(String::as_str).collect()
    }
}

fn workspace_graph_with_sources(
    workspace: &workspaces::WorkspaceMap,
    dependency_types: &[&str],
    sources: &crate::codebase::ts_source::SourceStore,
) -> BTreeMap<String, BTreeSet<String>> {
    let mut graph = BTreeMap::new();
    for package in &workspace.packages {
        let deps =
            edges::workspace_dependency_names(&package.dir, dependency_types, workspace, sources);
        graph.insert(package.name.clone(), deps);
    }
    graph
}

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod tests;
