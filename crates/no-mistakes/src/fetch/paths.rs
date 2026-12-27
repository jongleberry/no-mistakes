//! Projection of string exports for direct fetch calls. Following a re-export
//! for a value must not add the barrel's other modules to the route's calls.
use super::bindings::{binding, literal};
use super::file_facts::ParsedFileCache;
use super::types::FetchOccurrence;
use crate::codebase::{analysis_session::AnalysisSession, import_lookup::ImportLookup};
use anyhow::Result;
use no_mistakes_ts_facts::ast::{js_literal, module_export_name};
use oxc_ast::ast::{Declaration, Program, Statement};
use oxc_semantic::Semantic;
use std::collections::{HashMap, HashSet};
use std::path::Path;

#[derive(Clone)]
pub(super) enum Value {
    Text(String),
    Import(String, String),
}

#[derive(Clone, Default)]
pub(crate) struct PathFacts {
    pub(super) calls: Vec<(usize, Value)>,
    exports: HashMap<String, Value>,
    star: Option<String>,
}

impl PathFacts {
    pub(super) fn exports(program: &Program<'_>, semantic: &Semantic<'_>) -> Self {
        let mut facts = Self::default();
        let local =
            |name: &str| binding(semantic, semantic.scoping().get_root_binding(name.into())?);
        for statement in &program.body {
            match statement {
                Statement::ExportDeclaration(export) => {
                    if let Declaration::VariableDeclaration(vars) = &export.declaration {
                        for var in &vars.declarations {
                            if let Some(id) = var.id.get_binding_identifier() {
                                facts.insert(id.name.as_str(), local(id.name.as_str()));
                            }
                        }
                    }
                }
                Statement::ExportDefaultDeclaration(export) => {
                    if let Some(expr) = export.declaration.as_expression() {
                        let value = match expr.get_identifier_reference() {
                            Some(id) => local(id.name.as_str()),
                            None => literal(expr, 0).map(Value::Text),
                        };
                        facts.insert("default", value);
                    }
                }
                Statement::ExportNamedDeclaration(export) if !export.export_kind.is_type() => {
                    for spec in export
                        .specifiers
                        .iter()
                        .filter(|s| !s.export_kind.is_type())
                    {
                        let value = local(&module_export_name(&spec.local));
                        facts.insert(&module_export_name(&spec.exported), value);
                    }
                }
                Statement::ExportFromDeclaration(export) if !export.export_kind.is_type() => {
                    for spec in export
                        .specifiers
                        .iter()
                        .filter(|s| !s.export_kind.is_type())
                    {
                        let value = Value::Import(
                            js_literal(&export.source).into_owned(),
                            module_export_name(&spec.local).into_owned(),
                        );
                        facts.insert(&module_export_name(&spec.exported), Some(value));
                    }
                }
                // A sole wildcard cannot be ambiguous or shadowed by a local export.
                Statement::ExportAllDeclaration(export)
                    if program.body.len() == 1
                        && !export.export_kind.is_type()
                        && export.exported.is_none() =>
                {
                    facts.star = Some(js_literal(&export.source).into_owned());
                }
                _ => {}
            }
        }
        facts
    }

    fn insert(&mut self, name: &str, value: Option<Value>) {
        if let Some(value) = value {
            self.exports.insert(name.to_owned(), value);
        }
    }

    fn exported(&self, name: String) -> Option<Value> {
        if let Some(module) = &self.star {
            return (name != "default").then(|| Value::Import(module.clone(), name));
        }
        self.exports.get(&name).cloned()
    }
}

pub(super) struct Resolution<'a> {
    pub session: &'a AnalysisSession,
    pub root: &'a Path,
    pub lookup: &'a ImportLookup<'a>,
    pub cache: &'a mut ParsedFileCache,
}

impl Resolution<'_> {
    pub(super) fn apply(
        &mut self,
        file: &Path,
        facts: PathFacts,
        calls: &mut [FetchOccurrence],
    ) -> Result<()> {
        for (index, value) in facts.calls {
            if let Some(path) = self.resolve(file, value)? {
                let call = &mut calls[index];
                call.path = path;
                call.dynamic = false;
                call.unsupported = false;
            }
        }
        Ok(())
    }

    fn resolve(&mut self, file: &Path, mut value: Value) -> Result<Option<String>> {
        let mut from = file.to_path_buf();
        let mut seen = HashSet::new();
        loop {
            match value {
                Value::Text(text) => return Ok(Some(text)),
                Value::Import(module, name) => {
                    let Some(path) = self.lookup.module(&module, &from) else {
                        return Ok(None);
                    };
                    if !seen.insert((path.clone(), name.clone())) {
                        return Ok(None);
                    }
                    let read = self.cache.load_ref(self.session, &path, self.root)?;
                    let Some(next) = read.and_then(|facts| facts.paths.exported(name)) else {
                        return Ok(None);
                    };
                    value = next;
                    from = path;
                }
            }
        }
    }
}
