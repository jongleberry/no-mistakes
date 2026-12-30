use super::super::super::shared_project_arrays as imports;
use super::{apply_object_properties, assignments, shared, JestRawOptions};
use crate::codebase::ts_resolver::ImportResolution;
use crate::codebase::ts_source::unwrap_ts_wrappers;
use anyhow::Result;
use oxc_ast::ast::{Expression, Program, Statement};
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
            if let Statement::ImportDeclaration(import) = statement {
                imports::add_es_import_bindings(import, &mut imports);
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

    pub(super) fn apply_import(
        &self,
        expr: &Expression<'_>,
        options: &mut JestRawOptions,
    ) -> Result<bool> {
        let Expression::Identifier(id) = unwrap_ts_wrappers(expr) else {
            return Ok(false);
        };
        let Some(import) = self.imports.get(id.name.as_str()) else {
            return Ok(false);
        };
        let Some(path) = self.resolver.resolve(&import.source, self.path) else {
            return Ok(false);
        };
        if self.ancestors.contains(&path) {
            return Ok(false);
        }
        imports::read_imported_program(&path, |program, source| {
            let bindings = shared::top_level_object_bindings(program);
            let object = if import.imported == "default" {
                shared::default_export_object(program, &bindings)
            } else {
                imports::named_export_object(
                    program,
                    &import.imported,
                    &bindings,
                    |expr, bindings| {
                        shared::expression_config_object(expr, bindings, &mut BTreeSet::new())
                    },
                )
            };
            let Some(object) = object else {
                return Ok(false);
            };
            let scope = Scope::new(program, &path, self.resolver, &self.ancestors);
            apply_object_properties(
                object,
                &bindings,
                source,
                &scope,
                &mut BTreeSet::new(),
                options,
            )?;
            let names = if import.imported == "default" {
                assignments::exported_names(program, &bindings)
            } else {
                BTreeSet::from([import.imported.clone()])
            };
            assignments::apply(program, &names, &bindings, source, &scope, options)?;
            Ok(true)
        })
    }
}
