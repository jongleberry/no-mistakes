use super::super::options::EmbeddedSqlOptions;
use oxc_ast::ast::{ImportDeclarationSpecifier, ImportOrExportKind, Program, Statement};
use std::collections::HashMap;

pub(super) fn configured_namespaces(
    program: &Program<'_>,
    options: &EmbeddedSqlOptions,
) -> HashMap<String, String> {
    if options.import_specifier.is_empty() {
        return HashMap::new();
    }
    let mut names = HashMap::new();
    for statement in &program.body {
        let Statement::ImportDeclaration(import) = statement else {
            continue;
        };
        if import.import_kind == ImportOrExportKind::Type
            || !super::super::scoped_bindings::from_configured_module(
                no_mistakes_ts_facts::ast::js_literal(&import.source).as_ref(),
                &options.import_specifier,
            )
        {
            continue;
        }
        for specifier in import.specifiers.iter().flatten() {
            if let ImportDeclarationSpecifier::ImportNamespaceSpecifier(namespace) = specifier {
                names.insert(
                    namespace.local.name.to_string(),
                    no_mistakes_ts_facts::ast::js_literal(&import.source).into_owned(),
                );
            }
        }
    }
    names
}

pub(super) fn configured_values(
    program: &Program<'_>,
    options: &EmbeddedSqlOptions,
    bindings: &std::collections::HashSet<String>,
) -> HashMap<String, (String, String)> {
    let mut names = HashMap::new();
    for statement in &program.body {
        let Statement::ImportDeclaration(import) = statement else {
            continue;
        };
        if import.import_kind == ImportOrExportKind::Type
            || (!options.import_specifier.is_empty()
                && no_mistakes_ts_facts::ast::js_literal(&import.source).as_ref()
                    != options.import_specifier)
        {
            continue;
        }
        for specifier in import.specifiers.iter().flatten() {
            let (local, imported) = match specifier {
                ImportDeclarationSpecifier::ImportSpecifier(import_spec)
                    if import_spec.import_kind != ImportOrExportKind::Type =>
                {
                    (
                        import_spec.local.name.as_str(),
                        no_mistakes_ts_facts::ast::module_export_name(&import_spec.imported)
                            .into_owned(),
                    )
                }
                ImportDeclarationSpecifier::ImportDefaultSpecifier(default)
                    if !options.import_specifier.is_empty() =>
                {
                    (default.local.name.as_str(), "default".to_string())
                }
                _ => continue,
            };
            if options.import_specifier.is_empty() && !bindings.contains(local) {
                continue;
            }
            // Keep all configured export origins; see docs/rules/postgres-no-test-state-mutation.md.
            names.insert(
                local.to_string(),
                (
                    no_mistakes_ts_facts::ast::js_literal(&import.source).into_owned(),
                    imported,
                ),
            );
        }
    }
    names
}

pub(super) fn copy_streams(program: &Program<'_>) -> crate::fx::FxHashSet<String> {
    use no_mistakes_ts_facts::ast::{js_literal, module_export_name};
    let mut names = crate::fx::FxHashSet::default();
    for statement in &program.body {
        let Statement::ImportDeclaration(import) = statement else {
            continue;
        };
        if import.import_kind == ImportOrExportKind::Type
            || js_literal(&import.source) != "pg-copy-streams"
        {
            continue;
        }
        for binding in import.specifiers.iter().flatten() {
            if let ImportDeclarationSpecifier::ImportSpecifier(named) = binding {
                if named.import_kind != ImportOrExportKind::Type
                    && matches!(module_export_name(&named.imported).as_ref(), "from" | "to")
                {
                    names.insert(named.local.name.to_string());
                }
            }
        }
    }
    names
}
