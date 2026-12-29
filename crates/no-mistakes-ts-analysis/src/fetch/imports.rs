use crate::fetch::import_shape::{is_runtime_export, is_runtime_import};
use crate::fetch::resolve::resolve_import;
use anyhow::Result;
use no_mistakes_ts_facts::ast;
use oxc_ast::ast::{ImportDeclarationSpecifier, ImportOrExportKind, Statement};
use oxc_ast_visit::{walk, Visit};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

pub fn collect_imports(
    path: &Path,
    import_cache: &mut HashMap<PathBuf, Vec<PathBuf>>,
) -> Result<Vec<PathBuf>> {
    collect_imports_with_sources(path, import_cache, None)
}

pub fn collect_imports_with_sources(
    path: &Path,
    import_cache: &mut HashMap<PathBuf, Vec<PathBuf>>,
    sources: Option<&dyn crate::source_access::SourceAccess>,
) -> Result<Vec<PathBuf>> {
    let abs_path = path.canonicalize()?;
    if let Some(cached_imports) = import_cache.get(&abs_path) {
        return Ok(cached_imports.clone());
    }

    let source = crate::source_access::read_prepared_or_open(sources, &abs_path)
        .map_err(|error| anyhow::anyhow!("{error}"))?;
    let imports = ast::with_program(path, &source, |program, _source| {
        collect_imports_from_program(&abs_path, program, import_cache)
    })?;
    Ok(imports)
}

#[derive(Default)]
pub struct IdentifierReferenceCollector {
    pub identifiers: HashSet<String>,
    pub has_awaited_import: bool,
}

impl<'a> Visit<'a> for IdentifierReferenceCollector {
    fn visit_await_expression(&mut self, expr: &oxc_ast::ast::AwaitExpression<'a>) {
        // The fetch binding pass follows destructured awaited imports. An
        // unrelated await in a module with static imports needs no such pass.
        self.has_awaited_import |= matches!(
            expr.argument.get_inner_expression(),
            oxc_ast::ast::Expression::ImportExpression(_)
        );
        walk::walk_await_expression(self, expr);
    }

    fn visit_identifier_reference(&mut self, it: &oxc_ast::ast::IdentifierReference<'a>) {
        self.identifiers.insert(it.name.to_string());
        walk::walk_identifier_reference(self, it);
    }
}

pub fn collect_identifier_references(program: &oxc_ast::ast::Program<'_>) -> HashSet<String> {
    let mut collector = IdentifierReferenceCollector::default();
    collector.visit_program(program);
    collector.identifiers
}

/// The specifiers of the runtime imports the file refers to, in source order.
pub fn runtime_import_specifiers(
    program: &oxc_ast::ast::Program<'_>,
    referenced_identifiers: &HashSet<String>,
) -> Vec<String> {
    let mut specifiers = Vec::new();
    for stmt in &program.body {
        if let Statement::ImportDeclaration(import) = stmt {
            if is_runtime_import(import) && is_import_used(import, referenced_identifiers) {
                specifiers.push(no_mistakes_ts_facts::ast::js_literal(&import.source).into_owned());
            }
        }
    }
    specifiers
}

pub fn collect_runtime_imports_from_program(
    abs_path: &Path,
    program: &oxc_ast::ast::Program<'_>,
    referenced_identifiers: &HashSet<String>,
) -> Vec<PathBuf> {
    runtime_import_specifiers(program, referenced_identifiers)
        .iter()
        .filter_map(|specifier| resolve_import(abs_path, specifier))
        .collect()
}

pub fn is_import_used(
    import: &oxc_ast::ast::ImportDeclaration<'_>,
    referenced_identifiers: &HashSet<String>,
) -> bool {
    let Some(specifiers) = &import.specifiers else {
        return true;
    };
    if specifiers.is_empty() {
        return true;
    }

    for specifier in specifiers {
        let local_name = match specifier {
            ImportDeclarationSpecifier::ImportDefaultSpecifier(default_import) => {
                default_import.local.name.as_ref()
            }
            ImportDeclarationSpecifier::ImportNamespaceSpecifier(namespace_import) => {
                namespace_import.local.name.as_ref()
            }
            ImportDeclarationSpecifier::ImportSpecifier(import_specifier) => {
                import_specifier.local.name.as_ref()
            }
        };
        if referenced_identifiers.contains(local_name) {
            return true;
        }
    }

    false
}

include!("imports/program.rs");

#[cfg(test)]
mod tests;
