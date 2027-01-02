use super::{PreparedIntegrationRunnerConfigs, REQUEST_CACHES};
use crate::integration_tests::{project_config::resolve_config_path, types::ConfigProject};
use oxc_ast::ast::{
    Argument, ExportDefaultDeclarationKind, Expression, ImportDeclarationSpecifier,
    ObjectExpression, ObjectPropertyKind, Program, Statement,
};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// Only test selection consumes these gaps. A missing source pattern or import
/// does not make the project catalog incomplete.
#[derive(Clone, Debug, Default)]
pub struct VitestPlanGaps {
    pub projects: Vec<(PathBuf, u32)>,
    pub patterns: std::collections::BTreeSet<(PathBuf, &'static str)>,
    /// Whether each Storybook project's story list is incomplete. A single
    /// config can run the same story under several project filters.
    pub storybook_projects: BTreeMap<(PathBuf, Option<String>), bool>,
    pub unindexed_source: bool,
    pub sources: std::collections::BTreeSet<(PathBuf, u32)>,
}

pub(in crate::integration_tests) fn record_storybook_project(
    config: &Path,
    name: Option<&str>,
    incomplete: bool,
) {
    REQUEST_CACHES.with(|caches| {
        if let Some(cache) = caches.borrow_mut().last_mut() {
            let key = (config.to_owned(), name.map(str::to_owned));
            *cache.storybook_projects.entry(key).or_default() |= incomplete;
        }
    });
}

pub(in crate::integration_tests) fn record_vitest_pattern_gap(path: &Path, key: &'static str) {
    REQUEST_CACHES.with(|caches| {
        if let Some(cache) = caches.borrow_mut().last_mut() {
            cache.vitest_patterns.insert((path.to_owned(), key));
        }
    });
}

pub(in crate::integration_tests) fn record_vitest_source_gap(
    path: &Path,
    line: u32,
    unindexed: bool,
) {
    REQUEST_CACHES.with(|caches| {
        if let Some(cache) = caches.borrow_mut().last_mut() {
            cache.unindexed_vitest_source |= unindexed;
            cache.vitest_source_gaps.insert((path.to_owned(), line));
        }
    });
}

pub(crate) fn take_vitest_plan_gaps() -> VitestPlanGaps {
    REQUEST_CACHES.with(|caches| {
        let mut caches = caches.borrow_mut();
        let cache = caches
            .last_mut()
            .expect("runner discovery owns a request cache");
        VitestPlanGaps {
            projects: std::mem::take(&mut cache.unresolved_vitest_projects)
                .into_iter()
                .collect(),
            patterns: std::mem::take(&mut cache.vitest_patterns),
            storybook_projects: std::mem::take(&mut cache.storybook_projects),
            unindexed_source: std::mem::take(&mut cache.unindexed_vitest_source),
            sources: std::mem::take(&mut cache.vitest_source_gaps),
        }
    })
}

thread_local! {
    static UNRESOLVED: RefCell<Vec<BTreeMap<PathBuf, u32>>> = const { RefCell::new(Vec::new()) };
}

/// Run a config load and return the configs whose projects are not proven.
pub(crate) fn with_unresolved_vitest_projects<T>(
    load: impl FnOnce() -> T,
) -> (T, BTreeMap<PathBuf, u32>) {
    UNRESOLVED.with(|scopes| scopes.borrow_mut().push(BTreeMap::new()));
    let result = load();
    let unresolved = UNRESOLVED.with(|scopes| scopes.borrow_mut().pop());
    (result, unresolved.unwrap_or_default())
}

// Only a direct configuration with ordinary test globs proves the built-in
// JSON loader. Plugins, workspace inheritance and opaque helpers stay unknown.
pub(in crate::integration_tests) fn record_plain_config(path: &Path, program: &Program<'_>) {
    if plain_config(program) {
        REQUEST_CACHES.with(|caches| {
            if let Some(cache) = caches.borrow_mut().last_mut() {
                cache.plain_configs.insert(path.to_owned());
            }
        });
    }
}

pub(in crate::integration_tests) fn record_unresolved_vitest_projects(path: &Path, line: u32) {
    UNRESOLVED.with(|scopes| {
        for scope in scopes.borrow_mut().iter_mut() {
            scope.insert(path.to_owned(), line);
        }
    });
    REQUEST_CACHES.with(|caches| {
        if let Some(cache) = caches.borrow_mut().last_mut() {
            cache
                .unresolved_vitest_projects
                .insert(path.to_owned(), line);
        }
    });
}

impl PreparedIntegrationRunnerConfigs {
    pub(crate) fn plain_vitest_json(&self, projects: &[ConfigProject]) -> bool {
        REQUEST_CACHES.with(|caches| {
            let caches = caches.borrow();
            let cache = caches
                .last()
                .expect("runner discovery owns a request cache");
            !projects.is_empty()
                && projects.iter().all(|project| {
                    project.config.as_deref().is_some_and(|raw| {
                        cache
                            .plain_configs
                            .contains(&resolve_config_path(&self.root, raw))
                    })
                })
        })
    }
}

fn plain_config(program: &Program<'_>) -> bool {
    let root = match program.body.as_slice() {
        [Statement::ExportDefaultDeclaration(export)] => export.declaration.as_expression(),
        [Statement::ImportDeclaration(import), Statement::ExportDefaultDeclaration(export)]
            if !import.import_kind.is_type()
                && crate::ast::js_literal(&import.source) == "vitest/config" =>
        {
            let ExportDefaultDeclarationKind::CallExpression(call) = &export.declaration else {
                return false;
            };
            let [Argument::ObjectExpression(root)] = call.arguments.as_slice() else {
                return false;
            };
            return import.specifiers.iter().flatten().any(|specifier| {
                matches!(specifier, ImportDeclarationSpecifier::ImportSpecifier(binding)
                    if !binding.import_kind.is_type() && crate::ast::module_export_name(&binding.imported) == "defineConfig"
                    && call.callee.is_specific_id(binding.local.name.as_str()))
            }) && plain_options(root);
        }
        _ => None,
    };
    matches!(root, Some(Expression::ObjectExpression(object)) if plain_options(object))
}

fn plain_options(root: &ObjectExpression<'_>) -> bool {
    root.properties.iter().all(|property| {
        matches!(property, ObjectPropertyKind::ObjectProperty(test)
            if !test.key.is_computed() && test.key.is_specific_static_name("test")
            && matches!(&test.value, Expression::ObjectExpression(options)
                if options.properties.iter().all(|option| matches!(option,
                    ObjectPropertyKind::ObjectProperty(field)
                        if !field.key.is_computed() && (field.key.is_specific_static_name("include")
                            || field.key.is_specific_static_name("exclude"))))))
    })
}
