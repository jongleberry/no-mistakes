use super::super::super::shared_project_arrays as imports;
use super::{apply_object_properties, assign, assignments, json_merge, shared, JestRawOptions};
use crate::codebase::ts_resolver::ImportResolution;
use crate::codebase::ts_source::unwrap_ts_wrappers;
use anyhow::Result;
use oxc_ast::ast::{BindingPattern, Expression, Program, Statement};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

pub(super) struct Scope<'a> {
    pub(super) callback: bool,
    pub(super) path: &'a Path,
    resolver: &'a dyn ImportResolution,
    imports: BTreeMap<String, imports::ImportBinding>,
    ancestors: BTreeSet<PathBuf>,
}

impl<'a> Scope<'a> {
    pub(super) fn new(
        program: &Program<'_>,
        path: &'a Path,
        resolver: &'a dyn ImportResolution,
        ancestors: &BTreeSet<PathBuf>,
    ) -> Self {
        let mut imports = BTreeMap::new();
        for statement in &program.body {
            match statement {
                Statement::ImportDeclaration(import) => {
                    imports::add_es_import_bindings(import, &mut imports);
                }
                Statement::VariableDeclaration(decl) => {
                    for declarator in &decl.declarations {
                        let (BindingPattern::BindingIdentifier(id), Some(init)) =
                            (&declarator.id, &declarator.init)
                        else {
                            continue;
                        };
                        if let Some(source) = literal_require_source(init) {
                            imports.insert(
                                id.name.to_string(),
                                imports::ImportBinding {
                                    source,
                                    imported: "default".to_string(),
                                },
                            );
                        }
                    }
                }
                _ => {}
            }
        }
        let mut ancestors = ancestors.clone();
        ancestors.insert(path.to_owned());
        Self {
            callback: false,
            path,
            resolver,
            imports,
            ancestors,
        }
    }

    pub(super) fn resolve_local_import(&self, expr: &Expression<'_>) -> Option<(PathBuf, String)> {
        let unwrapped = unwrap_ts_wrappers(expr);
        let (source, imported) = match unwrapped {
            Expression::Identifier(id) => {
                let import = self.imports.get(id.name.as_str())?;
                (import.source.as_str(), import.imported.as_str())
            }
            _ => {
                let source = literal_require_source(unwrapped)?;
                let path = self.resolver.resolve(&source, self.path)?;
                return (!self.ancestors.contains(&path)).then(|| (path, "default".to_string()));
            }
        };
        let path = self.resolver.resolve(source, self.path)?;
        (!self.ancestors.contains(&path)).then(|| (path, imported.to_string()))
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
                let Ok(applied) = imports::read_imported_program(&path, |program, source| {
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
                            imports::named_export_object(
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
                    assignments::apply(program, &names, &bindings, source, &scope, options)?;
                    Ok(true)
                }) else {
                    return Ok(false);
                };
                Ok(applied)
            }
            _ => Ok(false),
        }
    }
}

pub(super) fn literal_require_source(expr: &Expression<'_>) -> Option<String> {
    let Expression::CallExpression(call) = unwrap_ts_wrappers(expr) else {
        return None;
    };
    let Expression::Identifier(callee) = unwrap_ts_wrappers(&call.callee) else {
        return None;
    };
    if callee.name != "require" || call.arguments.len() != 1 {
        return None;
    }
    shared::optional_string(call.arguments.first()?.as_expression()?, "")
}
