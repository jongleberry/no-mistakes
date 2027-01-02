use crate::codebase::dependencies::graph::{DepGraph, EdgeKind, TestRuntimeEdges};
use crate::codebase::ts_resolver::{normalize_path, ScopedImportResolver};
use crate::integration_tests::test_config::jest::mapper::{
    apply_compiled_mapper, compile_mapper, CompiledModuleNameMapping,
};
use crate::integration_tests::types::ConfigProject;
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_testing_engine::vitest_project_merge::RuntimeAliases;
use std::path::{Path, PathBuf};
use std::sync::Arc;

#[derive(Clone)]
#[doc(hidden)]
pub struct Aliases {
    config: PathBuf,
    is_jest: bool,
    jest: Vec<CompiledModuleNameMapping>,
    aliases: RuntimeAliases,
}

impl Aliases {
    #[doc(hidden)]
    pub fn new(root: &Path, project: &ConfigProject) -> Self {
        Self {
            config: crate::config::resolve(
                root,
                Path::new(project.config.as_deref().unwrap_or_default()),
            ),
            is_jest: project.jest.is_some(),
            jest: compile_mapper(&project.module_name_mapper).unwrap_or_default(),
            aliases: project.runtime_aliases.clone(),
        }
    }

    #[doc(hidden)]
    pub fn configured(&self) -> bool {
        !self.jest.is_empty() || !matches!(self.aliases, RuntimeAliases::Absent)
    }

    fn loads(
        &self,
        specifier: &str,
        entry: &Path,
        kind: EdgeKind,
        resolver: Option<&ScopedImportResolver<'_>>,
    ) -> Option<bool> {
        // Vite transforms imports. CommonJS require bypasses its alias plugin.
        if !self.is_jest && matches!(kind, EdgeKind::Require | EdgeKind::ConditionalRequire) {
            return Some(true);
        }
        let mapped = apply_compiled_mapper(&self.jest, specifier);
        let aliases = match &self.aliases {
            RuntimeAliases::Unknown => return None,
            RuntimeAliases::Absent => &[][..],
            RuntimeAliases::Vite(aliases) => aliases.as_slice(),
        };
        let replacement = mapped.first().cloned().or_else(|| {
            aliases.iter().find_map(|(key, target)| {
                let rest = specifier.strip_prefix(key)?;
                if key.ends_with('/') {
                    return Some(format!("{}/{rest}", target.trim_end_matches('/')));
                }
                (rest.is_empty() || rest.starts_with('/')).then(|| format!("{target}{rest}"))
            })
        });
        let Some(target) = replacement else {
            return Some(true);
        };
        if target == specifier {
            return Some(true);
        }
        let path = normalize_path(&crate::config::resolve(
            self.config.parent()?,
            Path::new(&target),
        ));
        if path == entry {
            return Some(true);
        }
        if mapped.len() > 1 || (!target.starts_with('.') && !Path::new(&target).is_absolute()) {
            return None;
        }
        let absolute = no_mistakes_invocation::RepoPath::slash_os_display(&path);
        resolver?
            .resolve(&absolute, &self.config)
            .map(|resolved| resolved == entry)
    }
}

#[doc(hidden)]
pub fn project(
    graph: &DepGraph,
    projects: &[Aliases],
    resolver: Option<&ScopedImportResolver<'_>>,
) -> Option<Arc<TestRuntimeEdges>> {
    if projects.iter().all(|p| !p.configured()) {
        return None;
    }
    Some(Arc::new(graph.project_test_runtime(|name, entry, kind| {
        let mut result = Some(false);
        for project in projects {
            match project.loads(name, entry, kind, resolver) {
                Some(true) => return Some(true),
                None => result = None,
                Some(false) => {}
            }
        }
        result
    })))
}

#[doc(hidden)]
pub fn finding(root: &Path, rule: &str, path: &Path) -> RuleFinding {
    let file = crate::codebase::ts_source::relative_slash_path(root, path);
    RuleFinding {
        message: format!("Cannot determine whether the runner loads a workspace entry from {file}. Use a static resolve.alias, test.alias or moduleNameMapper."),
        file,
        rule: rule.to_owned(),
        target: Some("unanalyzable".to_owned()),
        line: 1,
        import: None,
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
    }
}
