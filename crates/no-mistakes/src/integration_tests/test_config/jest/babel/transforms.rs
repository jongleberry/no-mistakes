//! Keep Jest's first-match order, including transforms that shadow babel-jest.
use super::super::ast::root_dir;
use crate::integration_tests::test_config::shared;
use oxc_ast::ast::{Expression, ObjectPropertyKind};
use serde_json::{Map, Value};
use std::{collections::BTreeMap, path::Path};

#[derive(Clone, Default)]
pub(in super::super) struct Transforms {
    pub(in super::super) unknown: bool,
    pub(in super::super) unknown_preset: bool,
    pub(in super::super) preset: Option<String>,
    pub(in super::super) entries: Option<Vec<(String, Value)>>,
    pub(in super::super) ignore: Option<Vec<String>>,
}

type Bindings<'a> = BTreeMap<String, &'a Expression<'a>>;

impl Transforms {
    pub(in super::super) fn overlay(&mut self, other: Self) {
        if other.preset.is_some() || other.unknown_preset {
            self.unknown_preset = other.unknown_preset;
            self.preset = other.preset;
        }
        if other.entries.is_some() {
            self.unknown = other.unknown;
            self.entries = other.entries;
        }
        if other.ignore.is_some() {
            self.ignore = other.ignore;
        }
    }

    pub(in super::super) fn read_json(&mut self, object: &Map<String, Value>) {
        if let Some(value) = object.get("preset").filter(|value| !value.is_null()) {
            self.preset = value.as_str().map(str::to_owned);
            self.unknown_preset = self.preset.is_none();
        }
        self.entries = object
            .get("transform")
            .and_then(Value::as_object)
            .map(|map| map.iter().map(|(k, v)| (k.clone(), v.clone())).collect());
        self.ignore = object
            .get("transformIgnorePatterns")
            .and_then(Value::as_array)
            .map(|items| {
                items
                    .iter()
                    .filter_map(Value::as_str)
                    .map(str::to_owned)
                    .collect()
            });
    }

    pub(in super::super) fn read<'a>(
        &mut self,
        key: &str,
        value: &'a Expression<'a>,
        bindings: &Bindings<'a>,
        source: &str,
        path: &Path,
    ) {
        let read = |expr| literal(expr, bindings, source, path);
        match key {
            "preset" => {
                self.preset = read(value).as_str().map(str::to_owned);
                self.unknown_preset = self.preset.is_none();
            }
            "transformIgnorePatterns" => {
                self.ignore = serde_json::from_value(read(value)).ok();
                self.unknown |= self.ignore.is_none();
            }
            _ => {}
        }
    }
}

pub(in super::super) fn literal<'a>(
    expr: &'a Expression<'a>,
    bindings: &Bindings<'a>,
    source: &str,
    path: &Path,
) -> Value {
    let value = nested(expr, bindings, source, path, 0, &mut |_| None);
    if value[0] == "babel-jest" && value.get(1).is_some_and(Value::is_null) {
        super::files::unread(path);
    }
    value
}

fn nested<'a>(
    expr: &'a Expression<'a>,
    bindings: &Bindings<'a>,
    source: &str,
    path: &Path,
    depth: u8,
    imported: &mut dyn FnMut(&Expression<'_>) -> Option<Value>,
) -> Value {
    if depth > 16 {
        return Value::Null;
    }
    let value = shared::expression_value(expr, bindings);
    if let Some(s) = shared::optional_string(value, source) {
        return Value::String(s);
    }
    if let Some(s) = root_dir::evaluate_file(value, bindings) {
        if s.starts_with('.') {
            return Value::String(super::super::mapper::slash_path(
                &path.parent().unwrap_or(path).join(s),
            ));
        }
        return Value::String(s);
    }
    match value {
        Expression::BooleanLiteral(flag) => Value::Bool(flag.value),
        Expression::ArrayExpression(array) => {
            let mut items = Vec::new();
            for element in &array.elements {
                if let oxc_ast::ast::ArrayExpressionElement::SpreadElement(spread) = element {
                    if let Value::Array(values) = nested(
                        &spread.argument,
                        bindings,
                        source,
                        path,
                        depth + 1,
                        imported,
                    ) {
                        items.extend(values);
                    } else {
                        super::files::unread(path);
                    }
                } else if let Some(expr) = element.as_expression() {
                    items.push(nested(expr, bindings, source, path, depth + 1, imported));
                }
            }
            Value::Array(items)
        }
        Expression::ObjectExpression(object) => {
            object_literal(object, bindings, source, path, depth, imported)
        }
        _ => Value::Null,
    }
}

pub(super) fn object_literal<'a>(
    object: &'a oxc_ast::ast::ObjectExpression<'a>,
    bindings: &Bindings<'a>,
    source: &str,
    path: &Path,
    depth: u8,
    imported: &mut dyn FnMut(&Expression<'_>) -> Option<Value>,
) -> Value {
    let mut result = Map::new();
    for property in &object.properties {
        match property {
            ObjectPropertyKind::ObjectProperty(p) => {
                if let Some(key) = shared::property_key_name(&p.key) {
                    let value = nested(&p.value, bindings, source, path, depth + 1, imported);
                    super::files::check_option(path, &key, &value);
                    result.insert(key, value);
                } else {
                    super::files::unread(path);
                }
            }
            ObjectPropertyKind::SpreadProperty(p) => {
                if let Value::Object(fields) = imported(&p.argument).unwrap_or_else(|| {
                    nested(&p.argument, bindings, source, path, depth + 1, imported)
                }) {
                    result.extend(fields);
                } else {
                    super::files::unread(path);
                    // Keep earlier paths alongside defaults. Wider search includes
                    // root-only and restricted relative lookups as well.
                    for key in ["configFile", "root", "cwd"] {
                        if let Some(file) = result.get_mut(key) {
                            if file.is_string() {
                                *file = Value::Array(vec![file.take()]);
                            } else if !file.is_array() {
                                *file = Value::Null;
                            }
                        }
                    }
                    result.insert("babelrc".into(), Value::Bool(true));
                    result.insert("babelrcRoots".into(), Value::Bool(true));
                    result.insert("rootMode".into(), Value::from("upward-optional"));
                }
            }
            _ => {}
        }
    }
    Value::Object(result)
}
