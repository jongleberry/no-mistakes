//! Which argument of a library call is SQL, as the configuration declares it.
//! The rules never read the library, so an undeclared function may take SQL
//! anywhere.

use crate::embedded::scoped_bindings::from_configured_module;
use crate::fx::{FxHashMap, FxHashSet};
use oxc_ast::ast::{
    Argument, CallExpression, ImportDeclaration, ImportDeclarationSpecifier, Program, Statement,
};

/// By local name: the position of the statement, or `None` for no statement.
pub type LibraryStatements = FxHashMap<String, Option<usize>>;

pub(super) fn library_statements(
    program: &Program<'_>,
    options: &crate::EmbeddedSqlOptions,
) -> LibraryStatements {
    let mut out = LibraryStatements::default();
    if options.library_functions.is_empty() {
        return out;
    }
    for statement in &program.body {
        let Statement::ImportDeclaration(import) = statement else {
            continue;
        };
        if !from_library(import, options) {
            continue;
        }
        for specifier in import.specifiers.iter().flatten() {
            let ImportDeclarationSpecifier::ImportSpecifier(specifier) = specifier else {
                continue;
            };
            let imported = no_mistakes_ts_facts::ast::module_export_name(&specifier.imported);
            let declared = options
                .library_functions
                .iter()
                .find(|function| function.name == imported);
            if let Some(function) = declared {
                out.insert(
                    specifier.local.name.to_string(),
                    function.statement_argument,
                );
            }
        }
    }
    out
}

/// The configured module or a subpath of it.
fn from_library(import: &ImportDeclaration<'_>, options: &crate::EmbeddedSqlOptions) -> bool {
    let source = no_mistakes_ts_facts::ast::js_literal(&import.source);
    !options.import_specifier.is_empty()
        && from_configured_module(source.as_ref(), &options.import_specifier)
}

/// The local names of the library's configured executor factories.
pub(super) fn openers(
    program: &Program<'_>,
    options: &crate::EmbeddedSqlOptions,
) -> FxHashSet<String> {
    let mut out = FxHashSet::default();
    for statement in &program.body {
        let Statement::ImportDeclaration(import) = statement else {
            continue;
        };
        if !from_library(import, options) {
            continue;
        }
        for specifier in import.specifiers.iter().flatten() {
            let ImportDeclarationSpecifier::ImportSpecifier(specifier) = specifier else {
                continue;
            };
            let imported = no_mistakes_ts_facts::ast::module_export_name(&specifier.imported);
            if options
                .executor_factory_names
                .iter()
                .any(|name| *name == imported)
            {
                out.insert(specifier.local.name.to_string());
            }
        }
    }
    out
}

/// The arguments of a call that can be SQL: all of them, unless the function
/// is declared. A spread at or before the declared position hides it.
pub(super) fn sql_arguments<'b, 'a>(
    call: &'b CallExpression<'a>,
    declared: Option<Option<usize>>,
) -> &'b [Argument<'a>] {
    let all = call.arguments.as_slice();
    match declared {
        None => all,
        Some(None) => &[],
        Some(Some(position)) => {
            let spread = all
                .iter()
                .take(position.saturating_add(1))
                .any(|argument| argument.as_expression().is_none());
            if spread {
                all
            } else {
                all.get(position..=position).unwrap_or_default()
            }
        }
    }
}
