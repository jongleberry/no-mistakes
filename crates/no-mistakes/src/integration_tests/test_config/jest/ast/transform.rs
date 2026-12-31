//! Resolve transform tables in the same lexical scope as Jest's other options.
use super::super::babel::transforms::literal;
use super::{shared, JestRawOptions, Scope};
use crate::integration_tests::test_config::shared_project_arrays as imports;
use oxc_ast::ast::{Expression, ObjectExpression, ObjectPropertyKind};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

type Bindings<'a> = BTreeMap<String, &'a Expression<'a>>;
type Entries = Vec<(String, Value)>;

pub(super) fn read<'a>(
    value: &'a Expression<'a>,
    bindings: &Bindings<'a>,
    source: &str,
    scope: &Scope<'_>,
    options: &mut JestRawOptions,
) {
    let mut entries = Vec::new();
    if let Expression::ObjectExpression(object) = value {
        collect(object, bindings, source, scope, options, &mut entries, 0);
    } else if !import(value, scope, options, &mut entries, 0) {
        unknown(&mut entries);
    }
    options.transforms.entries = Some(entries);
}

// An unread spread can override even an earlier known non-Babel transform.
fn unknown(entries: &mut Entries) {
    entries.insert(0, (".*".into(), Value::Null));
}

fn collect<'a>(
    object: &'a ObjectExpression<'a>,
    bindings: &Bindings<'a>,
    source: &str,
    scope: &Scope<'_>,
    options: &mut JestRawOptions,
    entries: &mut Entries,
    depth: u8,
) {
    if depth > 16 {
        unknown(entries);
        return;
    }
    for p in &object.properties {
        match p {
            ObjectPropertyKind::ObjectProperty(p) => {
                let Some(key) = shared::property_key_name(&p.key) else {
                    unknown(entries);
                    continue;
                };
                let value = literal(&p.value, bindings, source, scope.path);
                if let Some((_, old)) = entries.iter_mut().find(|(k, _)| k == &key) {
                    *old = value;
                } else {
                    entries.push((key, value));
                }
            }
            ObjectPropertyKind::SpreadProperty(p) => {
                if let Expression::ObjectExpression(inner) =
                    shared::expression_value(&p.argument, bindings)
                {
                    collect(inner, bindings, source, scope, options, entries, depth + 1);
                } else if !import(&p.argument, scope, options, entries, depth + 1) {
                    unknown(entries);
                }
            }
            _ => unknown(entries),
        }
    }
}

fn import(
    expr: &Expression<'_>,
    scope: &Scope<'_>,
    options: &mut JestRawOptions,
    entries: &mut Entries,
    depth: u8,
) -> bool {
    let Some((path, name)) = scope.resolve_local_import(expr) else {
        return false;
    };
    options.imported_configs.insert(path.clone());
    imports::read_imported_program(&path, |program, source| {
        let bindings = shared::top_level_object_bindings(program);
        let object = if name == "default" {
            shared::default_export_object(program, &bindings)
        } else {
            imports::named_export_object(program, &name, &bindings, |expr, b| {
                shared::expression_config_object(expr, b, &mut BTreeSet::new())
            })
            .or_else(|| commonjs(program, &name, &bindings))
        };
        let Some(object) = object else {
            return Ok(false);
        };
        let inner = Scope::new(program, &path, scope.resolver(), scope.ancestors());
        collect(object, &bindings, source, &inner, options, entries, depth);
        Ok(true)
    })
    .unwrap_or(false)
}

fn commonjs<'a>(
    program: &'a oxc_ast::ast::Program<'a>,
    name: &str,
    bindings: &Bindings<'a>,
) -> Option<&'a ObjectExpression<'a>> {
    use oxc_ast::ast::{AssignmentTarget, Statement};
    if let Some(object) = shared::default_export_object(program, bindings) {
        for property in &object.properties {
            let ObjectPropertyKind::ObjectProperty(prop) = property else {
                continue;
            };
            if shared::property_key_name(&prop.key).as_deref() == Some(name) {
                return shared::expression_config_object(
                    &prop.value,
                    bindings,
                    &mut BTreeSet::new(),
                );
            }
        }
    }
    program.body.iter().rev().find_map(|statement| {
        let Statement::ExpressionStatement(stmt) = statement else {
            return None;
        };
        let Expression::AssignmentExpression(assign) = &stmt.expression else {
            return None;
        };
        let AssignmentTarget::StaticMemberExpression(member) = &assign.left else {
            return None;
        };
        if !member.object.is_specific_id("exports") || member.property.name != name {
            return None;
        }
        shared::expression_config_object(&assign.right, bindings, &mut BTreeSet::new())
    })
}
