use super::{lang_targets, DiscoveredTests};
use crate::codebase::lang_frontends::source_text::read_frontend_source;
use crate::codebase::testing_analysis::discovered_tests::DiscoveryProjectWarning;
use crate::codebase::ts_source::{relative_slash_path, SourceStore};
use crate::config::v2::schema::PythonConfig;
use ruff_python_ast::statement_visitor::{walk_stmt, StatementVisitor};
use ruff_python_ast::Stmt;
use std::collections::BTreeMap;
use std::path::Path;

/// Apply the runner after discovery has removed support modules. Keep the
/// original filename heuristic when callers haven't opted into a runner.
pub fn configure_python_tests(
    root: &Path,
    sources: &SourceStore,
    config: &PythonConfig,
    discovered: &mut DiscoveredTests,
) {
    let layout = super::python_layout::PythonLayout::new(root, sources);
    super::python_support::split_with_layout(&layout, sources, discovered);
    let mut setup = BTreeMap::new();
    for (path, targets) in &mut discovered.targets_by_path {
        let file = relative_slash_path(root, path);
        if let Some(runner) = config.runner.as_deref() {
            for target in targets {
                lang_targets::configure_python(
                    target,
                    &file,
                    runner,
                    config.settings_module.as_deref(),
                );
            }
        } else if uses_django_test(path, sources) {
            let pytest = targets.iter().any(|target| {
                target
                    .base_command
                    .first()
                    .is_some_and(|cmd| cmd == "pytest")
            });
            if pytest {
                if layout.has_django_setup(path) {
                    continue;
                }
                // Keep read failures with the test so unrelated selections stay quiet.
                let configured = path
                    .ancestors()
                    .skip(1)
                    .take_while(|dir| dir.starts_with(root))
                    .any(|dir| {
                        match setup
                            .entry(dir)
                            .or_insert_with(|| django_setup(root, dir, sources))
                        {
                            Ok(found) => *found,
                            Err(warning) => {
                                discovered
                                    .command_warnings
                                    .insert(path.clone(), warning.clone());
                                true
                            }
                        }
                    });
                if configured {
                    continue;
                }
            }
            let reason = if pytest {
                "no Django pytest setup was found"
            } else {
                "the inferred unittest command does not initialize Django"
            };
            discovered.command_warnings.insert(path.clone(), DiscoveryProjectWarning {
                r#type: "python-django-runner".into(),
                file,
                message: format!("This test imports django.test and {reason}. Set tests.python.runner to django with tests.python.settingsModule, or select pytest or unittest explicitly."),
            });
        }
    }
}

fn django_setup(
    root: &Path,
    dir: &Path,
    sources: &SourceStore,
) -> Result<bool, DiscoveryProjectWarning> {
    let path = dir.join("conftest.py");
    if sources.inventory().id_for_normalized_path(&path).is_none() {
        return Ok(false);
    }
    let source = sources
        .read_source_path(&path)
        .map_err(|error| DiscoveryProjectWarning {
            r#type: "python-django-setup".into(),
            file: relative_slash_path(root, &path),
            message: format!("Cannot check Django pytest setup: {error}"),
        })?;
    Ok(sources
        .python_module(&path, &source)
        .is_ok_and(|module| conftest::configures_django(&module)))
}

fn uses_django_test(path: &Path, sources: &SourceStore) -> bool {
    let Ok(source) = read_frontend_source(path, sources) else {
        return false;
    };
    let Ok(module) = sources.python_module(path, &source) else {
        return false;
    };
    let mut imports = DjangoImports(false);
    imports.visit_body(&module.body);
    imports.0
}

struct DjangoImports(bool);

impl<'a> StatementVisitor<'a> for DjangoImports {
    fn visit_stmt(&mut self, stmt: &'a Stmt) {
        if self.0 {
            return;
        }
        let matches = |name: &str| name == "django.test" || name.starts_with("django.test.");
        match stmt {
            Stmt::Import(import) => {
                self.0 = import.names.iter().any(|name| matches(name.name.as_str()));
            }
            Stmt::ImportFrom(import) if import.level == 0 => {
                self.0 = import.module.as_ref().is_some_and(|module| {
                    matches(module.as_str())
                        || (module.as_str() == "django"
                            && import.names.iter().any(|name| name.name.as_str() == "test"))
                });
            }
            _ => walk_stmt(self, stmt),
        }
    }
}

#[path = "python_conftest.rs"]
mod conftest;
