use super::collect::{collect_object_string_values, collect_string_leaves};
pub use crate::facts::StaticExportValues;
use oxc_ast::ast::{
    Declaration, ExportDefaultDeclarationKind, Expression, ImportDeclarationSpecifier,
    ObjectPropertyKind, Program, Statement,
};
use std::path::{Path, PathBuf};

const DEFERRED_IMPORT_PREFIX: &str = "\0no-mistakes-playwright-import:";

pub fn resolve_imported_values(
    local_name: &str,
    program: &Program<'_>,
    importing_file: &Path,
) -> Vec<String> {
    resolve_imported_values_inner(local_name, program, importing_file, None, None)
}

pub fn resolve_imported_values_from_visible(
    local_name: &str,
    program: &Program<'_>,
    importing_file: &Path,
    visible_files: &no_mistakes_ts_facts::fx::PathSet,
    sources: Option<&dyn no_mistakes_ts_analysis::source_access::SourceAccess>,
) -> Vec<String> {
    resolve_imported_values_inner(
        local_name,
        program,
        importing_file,
        Some(visible_files),
        sources,
    )
}

pub fn defer_imported_values_from_visible(
    local_name: &str,
    program: &Program<'_>,
    importing_file: &Path,
    visible_files: &no_mistakes_ts_facts::fx::PathSet,
) -> Vec<String> {
    let Some((source, exported_name, is_default)) = find_import_info(local_name, program) else {
        return Vec::new();
    };
    let Some(path) = no_mistakes_ts_analysis::fetch::resolve::resolve_import_from_visible(
        importing_file,
        &source,
        visible_files,
    ) else {
        return Vec::new();
    };
    let payload = serde_json::to_string(&(
        no_mistakes_ts_facts::path_norm::normalize_path(&path),
        exported_name,
        is_default,
    ))
    .expect("deferred Playwright import marker is serializable");
    vec![format!("{DEFERRED_IMPORT_PREFIX}{payload}")]
}

pub fn resolve_deferred_import<'a>(
    value: &str,
    exports: &'a std::collections::HashMap<PathBuf, StaticExportValues>,
) -> Option<&'a [String]> {
    let payload = value.strip_prefix(DEFERRED_IMPORT_PREFIX)?;
    let (path, exported_name, is_default): (PathBuf, String, bool) =
        serde_json::from_str(payload).ok()?;
    Some(
        exports
            .get(&path)
            .map(|values| values.values(&exported_name, is_default))
            .unwrap_or_default(),
    )
}

pub fn collect_static_export_values(program: &Program<'_>) -> StaticExportValues {
    let mut facts = StaticExportValues::default();
    for statement in &program.body {
        match statement {
            Statement::ExportDeclaration(export) => match &export.declaration {
                Declaration::VariableDeclaration(variable) => {
                    for declarator in &variable.declarations {
                        let Some(name) = binding_ident_name(&declarator.id) else {
                            continue;
                        };
                        let mut values = Vec::new();
                        collect_from_named_declaration(&export.declaration, &name, &mut values);
                        if !values.is_empty() {
                            facts.named.insert(name, values);
                        }
                    }
                }
                Declaration::FunctionDeclaration(function) => {
                    record_named_function_export(
                        function.id.as_ref().map(|id| id.name.to_string()),
                        |name| {
                            let mut values = Vec::new();
                            collect_from_named_declaration(&export.declaration, name, &mut values);
                            values
                        },
                        &mut facts,
                    );
                }
                _ => {}
            },
            Statement::ExportDefaultDeclaration(export) => {
                collect_from_default_export(&export.declaration, &mut facts.default);
            }
            _ => {}
        }
    }
    facts
}

pub fn record_named_function_export(
    name: Option<String>,
    collect_values: impl FnOnce(&str) -> Vec<String>,
    facts: &mut StaticExportValues,
) {
    let Some(name) = name else {
        return;
    };
    let values = collect_values(&name);
    if !values.is_empty() {
        facts.named.insert(name, values);
    }
}

fn resolve_imported_values_inner(
    local_name: &str,
    program: &Program<'_>,
    importing_file: &Path,
    visible_files: Option<&no_mistakes_ts_facts::fx::PathSet>,
    sources: Option<&dyn no_mistakes_ts_analysis::source_access::SourceAccess>,
) -> Vec<String> {
    let Some((source_str, exported_name, is_default)) = find_import_info(local_name, program)
    else {
        return vec![];
    };

    let resolved_path = match visible_files {
        Some(visible) => no_mistakes_ts_analysis::fetch::resolve::resolve_import_from_visible(
            importing_file,
            &source_str,
            visible,
        ),
        None => {
            no_mistakes_ts_analysis::fetch::resolve::resolve_import(importing_file, &source_str)
        }
    };
    let Some(resolved_path) = resolved_path else {
        return vec![];
    };

    // Like an import that does not resolve, this leaves the selector dynamic.
    // ast-grep-ignore: no-discarded-source-read
    let Ok(source) =
        no_mistakes_ts_analysis::source_access::read_prepared_or_open(sources, &resolved_path)
    else {
        return vec![];
    };

    crate::ast::with_program(&resolved_path, &source, |target_program, _| {
        collect_exported_values(target_program, &exported_name, is_default)
    })
    .unwrap_or_default()
}

fn collect_exported_values(
    program: &Program<'_>,
    exported_name: &str,
    is_default: bool,
) -> Vec<String> {
    let mut values = Vec::new();

    for stmt in &program.body {
        match stmt {
            Statement::ExportDeclaration(export) => {
                collect_from_named_declaration(&export.declaration, exported_name, &mut values);
            }
            Statement::ExportDefaultDeclaration(export) if is_default => {
                collect_from_default_export(&export.declaration, &mut values);
            }
            _ => {}
        }
    }

    values
}

include!("cross_file_collect.rs");
