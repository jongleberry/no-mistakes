mod imports;

use super::super::super::shared_project_arrays as project_imports;
use super::{apply_object_properties, assign, assignments, json_merge, shared, JestRawOptions};
use crate::codebase::ts_resolver::ImportResolution;
use anyhow::Result;
use oxc_ast::ast::{Expression, Program};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

pub(super) struct Scope<'a> {
    pub(super) callback: bool,
    pub(super) path: &'a Path,
    resolver: &'a dyn ImportResolution,
    imports: BTreeMap<String, project_imports::ImportBinding>,
    ancestors: BTreeSet<PathBuf>,
}

impl<'a> Scope<'a> {
    pub(super) fn new(
        program: &Program<'_>,
        path: &'a Path,
        resolver: &'a dyn ImportResolution,
        ancestors: &BTreeSet<PathBuf>,
    ) -> Self {
        let mut ancestors = ancestors.clone();
        ancestors.insert(path.to_owned());
        Self {
            callback: false,
            path,
            resolver,
            imports: imports::collect_imports(program),
            ancestors,
        }
    }

    pub(super) fn imports(&self) -> &BTreeMap<String, project_imports::ImportBinding> {
        &self.imports
    }

    pub(super) fn resolve_local_import(&self, expr: &Expression<'_>) -> Option<(PathBuf, String)> {
        imports::resolve_local_import(
            expr,
            None,
            &self.imports,
            self.resolver,
            self.path,
            &self.ancestors,
        )
    }

    pub(super) fn resolve_local_import_with_bindings(
        &self,
        expr: &Expression<'_>,
        bindings: &BTreeMap<String, &Expression<'_>>,
    ) -> Option<(PathBuf, String)> {
        imports::resolve_local_import(
            expr,
            Some(bindings),
            &self.imports,
            self.resolver,
            self.path,
            &self.ancestors,
        )
    }

    pub(super) fn resolve_specifier(&self, source: &str) -> Option<PathBuf> {
        let resolved = self.resolver.resolve(source, self.path)?;
        (!imports::is_node_modules_path(&resolved) && !self.ancestors.contains(&resolved))
            .then_some(resolved)
    }

    pub(super) fn resolver(&self) -> &'a dyn ImportResolution {
        self.resolver
    }

    pub(super) fn ancestors(&self) -> &BTreeSet<PathBuf> {
        &self.ancestors
    }

    pub(super) fn apply_import(
        &self,
        expr: &Expression<'_>,
        options: &mut JestRawOptions,
    ) -> Result<bool> {
        let Some((path, imported)) = self.resolve_local_import(expr) else {
            return Ok(false);
        };
        options.imported_configs.insert(path.clone());
        match path.extension().and_then(|ext| ext.to_str()) {
            Some("json") => {
                let Ok(source) =
                    crate::integration_tests::runner_config::read_request_source(&path)
                else {
                    return Ok(false);
                };
                let Ok(parsed) = super::super::json::parse_json_options(&path, &source) else {
                    return Ok(false);
                };
                json_merge::apply_json_options(options, parsed);
                Ok(true)
            }
            Some("js" | "jsx" | "cjs" | "mjs" | "ts" | "tsx" | "cts" | "mts") => {
                let Ok(applied) =
                    project_imports::read_imported_program(&path, |program, source| {
                        let bindings = shared::top_level_object_bindings(program);
                        let scope = Scope::new(program, &path, self.resolver, &self.ancestors);
                        let applied_assign = imported == "default"
                            && assign::apply_exported_assign(
                                program, &bindings, source, &scope, options,
                            )?;
                        if !applied_assign {
                            let object = if imported == "default" {
                                shared::default_export_object(program, &bindings)
                            } else {
                                project_imports::named_export_object(
                                    program,
                                    &imported,
                                    &bindings,
                                    |expr, bindings| {
                                        shared::expression_config_object(
                                            expr,
                                            bindings,
                                            &mut BTreeSet::new(),
                                        )
                                    },
                                )
                            };
                            let Some(object) = object else {
                                return Ok(false);
                            };
                            apply_object_properties(
                                object,
                                &bindings,
                                source,
                                &scope,
                                &mut BTreeSet::new(),
                                options,
                            )?;
                        }
                        let names = if imported == "default" {
                            assignments::exported_names(program, &bindings)
                        } else {
                            BTreeSet::from([imported.clone()])
                        };
                        let changed = assignments::apply(
                            program, &names, &bindings, source, &scope, options,
                        )?;
                        if changed {
                            options.partly_read = true;
                            options.test_match_has_dynamic = true;
                            crate::integration_tests::runner_config::record_unresolved_jest_config(
                                &path, 1,
                            );
                            super::setup::add(
                                options,
                                super::setup::unread(None, source, expr, &path, 1),
                            );
                        }
                        Ok(true)
                    })
                else {
                    return Ok(false);
                };
                Ok(applied)
            }
            _ => Ok(false),
        }
    }
}
