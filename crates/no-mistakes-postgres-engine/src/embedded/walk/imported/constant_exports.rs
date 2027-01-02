use super::super::super::const_literals::LiteralObjects;
use super::super::super::ScopeVisitor;
use crate::embedded::helpers::{sentinel, ExportedConstant};
use crate::embedded::source_positions::origins;
use crate::embedded::walk::resolve::exact_origins::matching_origins;
use crate::embedded::walk::resolve::functions::provenance::RecoveredSql;
use crate::embedded::{unpublished_sql_text, EmbeddedSqlKind};
use crate::fx::FxHashMap;
use no_mistakes_ts_facts::syntax_helpers::{byte_offset_to_line, unwrap_ts_wrappers};
use oxc_ast::ast::{
    Declaration, ExportNamedDeclaration, Expression, ImportOrExportKind, Program, Statement,
    VariableDeclarationKind,
};
use std::cell::OnceCell;

#[path = "default_export.rs"]
mod default_export;
#[path = "fragment_scan.rs"]
mod fragment_scan;

use super::names::{binding_name, local_name};

type Initializers<'p, 'a> = FxHashMap<&'a str, &'p Expression<'a>>;

fn constant_initializers<'p, 'a>(program: &'p Program<'a>) -> Initializers<'p, 'a> {
    program
        .body
        .iter()
        .filter_map(|statement| match statement {
            Statement::VariableDeclaration(declaration) => Some(declaration.as_ref()),
            Statement::ExportDeclaration(export) => match &export.declaration {
                Declaration::VariableDeclaration(declaration) => Some(declaration.as_ref()),
                _ => None,
            },
            _ => None,
        })
        .filter(|declaration| declaration.kind == VariableDeclarationKind::Const)
        .flat_map(|declaration| &declaration.declarations)
        .filter_map(|declarator| Some((binding_name(&declarator.id)?, declarator.init.as_ref()?)))
        .collect()
}

pub(in crate::embedded::walk) fn snapshot_exports(
    visitor: &mut ScopeVisitor<'_>,
    program: &Program<'_>,
) {
    super::records::snapshot_records(visitor, program);
    fragment_scan::scan_fragment_exports(visitor, program);
    let exact_origins = visitor.exact_sql_origins;
    let initializers = OnceCell::new();
    let initializers = || initializers.get_or_init(|| constant_initializers(program));
    for statement in &program.body {
        match statement {
            Statement::ExportDeclaration(export) => {
                let Declaration::VariableDeclaration(declaration) = &export.declaration else {
                    continue;
                };
                if declaration.kind != VariableDeclarationKind::Const {
                    continue;
                }
                for declarator in &declaration.declarations {
                    record_export(
                        visitor,
                        binding_name(&declarator.id),
                        declarator.init.as_ref().filter(|init| {
                            exact_origins
                                || matches!(unwrap_ts_wrappers(init), Expression::NumericLiteral(_))
                        }),
                    );
                }
            }
            Statement::ExportNamedDeclaration(export) => {
                record_named(visitor, export, initializers());
            }
            Statement::ExportDefaultDeclaration(export) => {
                default_export::record(visitor, export, initializers);
            }
            _ => {}
        }
    }
}

fn record_named(
    visitor: &mut ScopeVisitor<'_>,
    export: &ExportNamedDeclaration<'_>,
    initializers: &Initializers<'_, '_>,
) {
    if export.export_kind == ImportOrExportKind::Type {
        return;
    }
    for specifier in &export.specifiers {
        if specifier.export_kind == ImportOrExportKind::Type {
            continue;
        }
        let name = local_name(&specifier.local);
        record_export(
            visitor,
            name,
            name.and_then(|name| initializers.get(name).copied()),
        );
    }
}

fn record_export(
    visitor: &mut ScopeVisitor<'_>,
    name: Option<&str>,
    initializer: Option<&Expression<'_>>,
) {
    let Some(name) = name else {
        return;
    };
    let Some(constant) = exported_constant(visitor, name, initializer) else {
        return;
    };
    visitor
        .exported_constants
        .insert(name.to_string(), constant);
}

fn exported_constant(
    visitor: &ScopeVisitor<'_>,
    name: &str,
    initializer: Option<&Expression<'_>>,
) -> Option<ExportedConstant> {
    // A numeric literal fixes a scalar value even though it carries no SQL:
    // the importer binds it, and it can never be a fragment.
    if let Some(Expression::NumericLiteral(number)) = initializer.map(unwrap_ts_wrappers) {
        let sql = visitor.source[number.span.start as usize..number.span.end as usize].to_string();
        return Some(ExportedConstant {
            numeric: true,
            member_read: None,
            fragment: false,
            sql: RecoveredSql {
                invocations: Default::default(),
                origins: vec![0; sql.len()],
                sql,
                line: byte_offset_to_line(visitor.source, number.span.start as usize),
                positions: Vec::new(),
            },
        });
    }
    let binding = visitor.lookup(name)?;
    if binding.kind != EmbeddedSqlKind::ImmutableLocal {
        return None;
    }
    let sql = binding.sql.clone()?;
    if sql.contains('\0') || sentinel::contains(&sql) {
        return None;
    }
    let fragment = is_fragment(&visitor.literal_objects, &visitor.scopes, name);
    let text = visitor.literal_objects.is_text_const(&visitor.scopes, name);
    if fragment == text {
        return None;
    }
    Some(ExportedConstant {
        numeric: false,
        member_read: None,
        fragment,
        sql: RecoveredSql {
            invocations: Default::default(),
            origins: initializer
                .and_then(|expr| {
                    if unpublished_sql_text(expr).as_deref() == Some(sql.as_str()) {
                        let offsets = origins::expression(expr, visitor.source, &sql);
                        return (offsets.len() == sql.len()).then_some(offsets);
                    }
                    matching_origins(visitor, expr, &sql)
                })
                .unwrap_or_else(|| vec![0; sql.len()]),
            sql,
            line: binding.line,
            positions: binding.sql_source_positions,
        },
    })
}

fn is_fragment(
    objects: &LiteralObjects,
    scopes: &[std::collections::HashMap<String, super::super::super::BindingState>],
    name: &str,
) -> bool {
    objects
        .fragment_consts
        .iter()
        .zip(scopes)
        .rev()
        .find(|(_, scope)| scope.contains_key(name))
        .is_some_and(|(names, _)| names.contains(name))
}
