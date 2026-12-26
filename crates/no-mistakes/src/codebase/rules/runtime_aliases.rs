use no_mistakes_rule_kernel::finding::RuleFinding;
use crate::codebase::dependencies::graph::{DepGraph, TestRuntimeEdges};
use crate::codebase::ts_resolver::normalize_path;
use crate::integration_tests::test_config::jest::mapper::{apply_compiled_mapper, compile_mapper, CompiledModuleNameMapping};
use crate::integration_tests::types::ConfigProject;
use std::path::{Path, PathBuf};
use std::sync::Arc;

#[derive(Clone)]
pub(super) struct Aliases {
    config: PathBuf,
    jest: Vec<CompiledModuleNameMapping>,
    vite: Result<Vec<(String, String)>, ()>,
}

impl Aliases {
    pub(super) fn new(root: &Path, project: &ConfigProject) -> Self {
        Self {
            config: root.join(project.config.as_deref().unwrap_or_default()),
            jest: compile_mapper(&project.module_name_mapper).unwrap_or_default(),
            vite: project.vitest_aliases.clone().unwrap_or_else(|| Ok(Vec::new())),
        }
    }

    fn loads(&self, specifier: &str, entry: &Path) -> Option<bool> {
        let mapped = apply_compiled_mapper(&self.jest, specifier);
        let aliases = self.vite.as_ref().ok()?;
        let replacement = mapped.first().cloned().or_else(|| {
            aliases.iter().find_map(|(key, target)| {
                let rest = specifier.strip_prefix(key)?;
                (rest.is_empty() || rest.starts_with('/')).then(|| format!("{target}{rest}"))
            })
        });
        let Some(target) = replacement else { return Some(true) };
        if target == specifier { return Some(true); }
        let path = normalize_path(&self.config.parent()?.join(&target));
        if path == entry { return Some(true); }
        if mapped.len() > 1 || (!target.starts_with('.') && !Path::new(&target).is_absolute()) {
            return None;
        }
        Some(false)
    }
}

pub(super) fn project(graph: &DepGraph, projects: &[Aliases]) -> Option<Arc<TestRuntimeEdges>> {
    if projects.iter().all(|p| p.jest.is_empty() && matches!(&p.vite, Ok(v) if v.is_empty())) {
        return None;
    }
    Some(Arc::new(graph.project_test_runtime(|name, entry| {
        let mut result = Some(false);
        for project in projects {
            match project.loads(name, entry) {
                Some(true) => return Some(true),
                None => result = None,
                Some(false) => {}
            }
        }
        result
    })))
}

pub(super) fn finding(root: &Path, rule: &str, path: &Path) -> RuleFinding {
    let file = crate::codebase::ts_source::relative_slash_path(root, path);
    RuleFinding {
        message: format!("Cannot determine whether the runner loads a workspace entry from {file}. Use a static resolve.alias or moduleNameMapper."),
        file,
        rule: rule.to_owned(),
        target: Some("unanalyzable".to_owned()),
        line: 1,
        import: None,
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
    }
}
