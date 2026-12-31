//! Keep Jest's first-match order, including transforms that shadow babel-jest.
use super::super::ast::root_dir;
use crate::integration_tests::test_config::shared;
use oxc_ast::ast::{Expression, ObjectPropertyKind};
use serde_json::{Map, Value};
use std::{collections::BTreeMap, path::Path};

#[derive(Clone, Default)]
pub(in super::super) struct Transforms {
    pub(super) preset: Option<String>,
    pub(super) entries: Option<Vec<(String, Value)>>,
    pub(super) ignore: Option<Vec<String>>,
}

type Bindings<'a> = BTreeMap<String, &'a Expression<'a>>;

impl Transforms {
    pub(in super::super) fn inherit(&mut self, parent: &Self) {
        let own = std::mem::replace(self, parent.clone());
        self.overlay(own);
    }

    pub(in super::super) fn overlay(&mut self, other: Self) {
        if other.preset.is_some() {
            self.preset = other.preset;
        }
        if other.entries.is_some() {
            self.entries = other.entries;
        }
        if other.ignore.is_some() {
            self.ignore = other.ignore;
        }
    }

    pub(in super::super) fn read_json(&mut self, object: &Map<String, Value>) {
        self.preset = object
            .get("preset")
            .and_then(Value::as_str)
            .map(str::to_owned);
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
        match (key, value) {
            ("preset", _) => self.preset = read(value).as_str().map(str::to_owned),
            ("transform", Expression::ObjectExpression(object)) => {
                self.entries = Some(
                    object
                        .properties
                        .iter()
                        .filter_map(|p| {
                            let ObjectPropertyKind::ObjectProperty(p) = p else {
                                return None;
                            };
                            Some((shared::property_key_name(&p.key)?, read(&p.value)))
                        })
                        .collect(),
                );
            }
            ("transformIgnorePatterns", _) => {
                self.ignore = serde_json::from_value(read(value)).ok();
            }
            _ => {}
        }
    }
}

fn literal<'a>(
    expr: &'a Expression<'a>,
    bindings: &Bindings<'a>,
    source: &str,
    path: &Path,
) -> Value {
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
        Expression::ArrayExpression(array) => Value::Array(
            array
                .elements
                .iter()
                .filter_map(|e| e.as_expression())
                .map(|e| literal(e, bindings, source, path))
                .collect(),
        ),
        Expression::ObjectExpression(object) => Value::Object(
            object
                .properties
                .iter()
                .filter_map(|p| {
                    let ObjectPropertyKind::ObjectProperty(p) = p else {
                        return None;
                    };
                    let key = shared::property_key_name(&p.key)?;
                    matches!(
                        key.as_str(),
                        "configFile" | "rootMode" | "root" | "cwd" | "babelrc" | "babelrcRoots"
                    )
                    .then(|| (key, literal(&p.value, bindings, source, path)))
                })
                .collect(),
        ),
        _ => Value::Null,
    }
}

/// Only the two options controlling relative config lookup are relevant here.
/// Keep tracking the file itself even when a factory cannot be evaluated.
pub(super) fn relative_options(path: &Path) -> Option<Value> {
    let source = super::read_request_source(path).ok()?;
    if path.extension().is_some_and(|ext| ext == "json") {
        return jsonc_parser::parse_to_serde_value(&source, &Default::default()).ok()?;
    }
    super::with_program(path, &source, |program, source| {
        let bindings = shared::top_level_object_bindings(program);
        let object = shared::default_export_object(program, &bindings)?;
        Some(Value::Object(
            object
                .properties
                .iter()
                .filter_map(|p| {
                    let ObjectPropertyKind::ObjectProperty(p) = p else {
                        return None;
                    };
                    let key = shared::property_key_name(&p.key)?;
                    matches!(key.as_str(), "babelrc" | "babelrcRoots")
                        .then(|| (key, literal(&p.value, &bindings, source, path)))
                })
                .collect(),
        ))
    })
    .ok()?
}
