//! Snapshots exported `as const` object records for cross-file identifier expansion.

use super::super::super::closed_values::unwrap_const_preserving;
use super::super::super::ScopeVisitor;
use super::names::{binding_name, local_name};
use crate::embedded::helpers::{sentinel, ConstRecordValue, ExportedConstRecord};
use crate::fx::{FxHashMap, FxHashSet};
use no_mistakes_ts_facts::syntax_helpers::{byte_offset_to_line, cooked_property_key_name};
use oxc_ast::ast::{
    Declaration, ExportDefaultDeclaration, ExportDefaultDeclarationKind, ExportSpecifier,
    Expression, IdentifierReference, ImportOrExportKind, ObjectPropertyKind, Program, Statement,
    TSType, VariableDeclarationKind,
};
use oxc_ast_visit::{walk, Visit};
use oxc_span::GetSpan;
use std::collections::BTreeMap;

const MAX_DEPTH: u8 = 8;
const MAX_ENTRIES: usize = 256;
const DEFAULT_LOCAL: &str = "default";

pub(in crate::embedded::walk) fn snapshot_records(
    visitor: &mut ScopeVisitor<'_>,
    program: &Program<'_>,
) {
    let mut decls: FxHashMap<&str, ExportedConstRecord> = FxHashMap::default();
    let mut exported_names: FxHashSet<&str> = FxHashSet::default();

    for statement in &program.body {
        match statement {
            Statement::VariableDeclaration(decl) if decl.kind == VariableDeclarationKind::Const => {
                collect_decls(decl, visitor.source, &mut decls, None);
            }
            Statement::ExportDeclaration(export) => {
                if let Declaration::VariableDeclaration(decl) = &export.declaration {
                    if decl.kind == VariableDeclarationKind::Const {
                        collect_decls(decl, visitor.source, &mut decls, Some(&mut exported_names));
                    }
                }
            }
            Statement::ExportNamedDeclaration(export)
                if export.export_kind != ImportOrExportKind::Type =>
            {
                exported_names.extend(
                    export
                        .specifiers
                        .iter()
                        .filter(|s| s.export_kind != ImportOrExportKind::Type)
                        .filter_map(|s| local_name(&s.local)),
                );
            }
            Statement::ExportDefaultDeclaration(export) => match &export.declaration {
                ExportDefaultDeclarationKind::Identifier(id) => {
                    exported_names.insert(id.name.as_str());
                }
                _ => {
                    if let Some(record) = export
                        .declaration
                        .as_expression()
                        .and_then(|e| extract_record(e, visitor.source))
                    {
                        visitor
                            .exported_const_records
                            .insert(DEFAULT_LOCAL.to_string(), record);
                    }
                }
            },
            _ => {}
        }
    }

    exported_names.retain(|name| decls.contains_key(name));
    if exported_names.is_empty() {
        return;
    }

    let mut checker = UnsafeRefChecker {
        candidates: &exported_names,
        unsafe_names: FxHashSet::default(),
    };
    checker.visit_program(program);
    let unsafe_names = checker.unsafe_names;
    for &name in &exported_names {
        if !unsafe_names.contains(name) {
            if let Some(record) = decls.remove(name) {
                visitor
                    .exported_const_records
                    .insert(name.to_string(), record);
            }
        }
    }
}

fn collect_decls<'a>(
    decl: &oxc_ast::ast::VariableDeclaration<'a>,
    source: &str,
    decls: &mut FxHashMap<&'a str, ExportedConstRecord>,
    mut exported: Option<&mut FxHashSet<&'a str>>,
) {
    for declarator in &decl.declarations {
        if declarator.type_annotation.is_some() {
            continue;
        }
        let (Some(name), Some(init)) = (binding_name(&declarator.id), declarator.init.as_ref())
        else {
            continue;
        };
        let Some(record) = extract_record(init, source) else {
            continue;
        };
        decls.insert(name, record);
        if let Some(exported) = exported.as_deref_mut() {
            exported.insert(name);
        }
    }
}

fn extract_record(expr: &Expression<'_>, source: &str) -> Option<ExportedConstRecord> {
    let (Expression::ObjectExpression(object), true) = unwrap_const_preserving(expr) else {
        return None;
    };
    let mut budget = MAX_ENTRIES;
    let fields = extract_object(object.as_ref(), MAX_DEPTH, &mut budget)?;
    (!fields.is_empty()).then(|| ExportedConstRecord {
        fields,
        line: byte_offset_to_line(source, expr.span().start as usize),
    })
}

fn extract_object(
    object: &oxc_ast::ast::ObjectExpression<'_>,
    depth: u8,
    budget: &mut usize,
) -> Option<BTreeMap<String, ConstRecordValue>> {
    let depth = depth.checked_sub(1)?;
    let mut fields = BTreeMap::new();
    for property in &object.properties {
        let ObjectPropertyKind::ObjectProperty(property) = property else {
            return None;
        };
        let key = (!property.key.is_computed())
            .then(|| cooked_property_key_name(&property.key))
            .flatten()
            .filter(|k| k != "__proto__")?;
        *budget = budget.checked_sub(1)?;
        let value = extract_value(&property.value, depth, budget)?;
        fields.insert(key.into_owned(), value);
    }
    Some(fields)
}

fn extract_value(expr: &Expression<'_>, depth: u8, budget: &mut usize) -> Option<ConstRecordValue> {
    if depth == 0 {
        return None;
    }
    match unwrap_const_preserving(expr).0 {
        Expression::StringLiteral(literal) => valid_text(literal.value.as_str()?),
        Expression::TemplateLiteral(template) if template.expressions.is_empty() => {
            valid_text(template.quasis[0].value.cooked?.as_str()?)
        }
        Expression::ObjectExpression(object) => {
            let fields = extract_object(object.as_ref(), depth, budget)?;
            (!fields.is_empty()).then_some(ConstRecordValue::Object(fields))
        }
        _ => None,
    }
}

fn valid_text(text: &str) -> Option<ConstRecordValue> {
    (!text.contains('\0') && !sentinel::contains(text))
        .then(|| ConstRecordValue::Text(text.to_owned()))
}

struct UnsafeRefChecker<'a> {
    candidates: &'a FxHashSet<&'a str>,
    unsafe_names: FxHashSet<&'a str>,
}

impl<'a> Visit<'a> for UnsafeRefChecker<'a> {
    fn visit_ts_type(&mut self, _it: &TSType<'a>) {}
    fn visit_export_specifier(&mut self, _it: &ExportSpecifier<'a>) {}
    fn visit_export_default_declaration(&mut self, it: &ExportDefaultDeclaration<'a>) {
        if !matches!(it.declaration, ExportDefaultDeclarationKind::Identifier(_)) {
            walk::walk_export_default_declaration(self, it);
        }
    }
    fn visit_identifier_reference(&mut self, it: &IdentifierReference<'a>) {
        if let Some(&name) = self.candidates.get(it.name.as_str()) {
            self.unsafe_names.insert(name);
        }
    }
}
