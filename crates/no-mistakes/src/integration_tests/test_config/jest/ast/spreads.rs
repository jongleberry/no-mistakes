use super::super::super::shared_project_arrays as imports;
use super::{apply_object_properties, assign, assignments, shared, JestRawOptions};
use crate::codebase::ts_resolver::ImportResolution;
use crate::codebase::ts_source::unwrap_ts_wrappers;
use anyhow::Result;
use oxc_ast::ast::{BindingPattern, Expression, Program, Statement};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

pub(super) struct Scope<'a> {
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
            path,
            resolver,
            imports,
            ancestors,
        }
    }

    pub(super) fn apply_import(
        &self,
        expr: &Expression<'_>,
        options: &mut JestRawOptions,
    ) -> Result<bool> {
        let unwrapped = unwrap_ts_wrappers(expr);
        let (source, imported) = match unwrapped {
            Expression::Identifier(id) => {
                let Some(import) = self.imports.get(id.name.as_str()) else {
                    return Ok(false);
                };
                (import.source.as_str(), import.imported.as_str())
            }
            _ => {
                let Some(source) = literal_require_source(unwrapped) else {
                    return Ok(false);
                };
                return self.apply_resolved(&source, "default", options);
            }
        };
        self.apply_resolved(source, imported, options)
    }

    fn apply_resolved(
        &self,
        source: &str,
        imported: &str,
        options: &mut JestRawOptions,
    ) -> Result<bool> {
        let Some(path) = self.resolver.resolve(source, self.path) else {
            return Ok(false);
        };
        if self.ancestors.contains(&path) {
            return Ok(false);
        }
        options.imported_configs.insert(path.clone());
        imports::read_imported_program(&path, |program, source| {
            let bindings = shared::top_level_object_bindings(program);
            let scope = Scope::new(program, &path, self.resolver, &self.ancestors);
            if imported == "default" {
                if let Some(assigned) =
                    assign::parse_exported_assign(program, &bindings, source, &scope)?
                {
                    options.add(assigned);
                    return Ok(true);
                }
            }
            let object = if imported == "default" {
                shared::default_export_object(program, &bindings)
            } else {
                imports::named_export_object(program, imported, &bindings, |expr, bindings| {
                    shared::expression_config_object(expr, bindings, &mut BTreeSet::new())
                })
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
            let names = if imported == "default" {
                assignments::exported_names(program, &bindings)
            } else {
                BTreeSet::from([imported.to_string()])
            };
            assignments::apply(program, &names, &bindings, source, &scope, options)?;
            Ok(true)
        })
    }
}

fn literal_require_source(expr: &Expression<'_>) -> Option<String> {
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
