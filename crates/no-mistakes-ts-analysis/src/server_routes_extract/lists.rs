//! Keep only the literal columns needed by route registrations.
use no_mistakes_ts_facts::{ast::js_literal, syntax_helpers::static_property_key_name};
use oxc_ast::ast::{
    BindingPattern, Declaration, Expression, ObjectPropertyKind, Program, Statement,
    VariableDeclarationKind,
};
use std::collections::BTreeMap;

#[derive(Clone, Debug)]
pub enum List {
    Array(Vec<String>),
    Object(BTreeMap<String, Cell>),
}
#[derive(Clone, Debug)]
pub enum Cell {
    Text(String),
    Fields(BTreeMap<String, String>),
    Unknown,
}

#[derive(Clone, Debug)]
pub enum Column {
    Item,
    Key,
    Value,
    Field(String),
}

fn text(expr: &Expression<'_>) -> Option<String> {
    let Expression::StringLiteral(s) = expr.get_inner_expression() else {
        return None;
    };
    Some(js_literal(s).into_owned())
}

fn object<'a>(expr: &'a Expression<'a>) -> Option<BTreeMap<String, &'a Expression<'a>>> {
    let Expression::ObjectExpression(obj) = expr.get_inner_expression() else {
        return None;
    };
    let mut values = BTreeMap::new();
    for prop in &obj.properties {
        let ObjectPropertyKind::ObjectProperty(prop) = prop else {
            return None;
        };
        let name = static_property_key_name(&prop.key)?.into_owned();
        if name == "__proto__" {
            return None;
        }
        values.insert(name, &prop.value);
    }
    Some(values)
}

fn cell(expr: &Expression<'_>) -> Cell {
    if let Some(value) = text(expr) {
        return Cell::Text(value);
    }
    let Some(fields) = object(expr) else {
        return Cell::Unknown;
    };
    Cell::Fields(
        fields
            .into_iter()
            .filter_map(|(key, value)| Some((key, text(value)?)))
            .collect(),
    )
}

impl List {
    pub fn read(expr: &Expression<'_>) -> Option<Self> {
        if let Expression::ArrayExpression(array) = expr.get_inner_expression() {
            return array
                .elements
                .iter()
                .map(|item| text(item.as_expression()?))
                .collect::<Option<_>>()
                .map(Self::Array);
        }
        Some(Self::Object(
            object(expr)?
                .into_iter()
                .map(|(key, value)| (key, cell(value)))
                .collect(),
        ))
    }

    pub fn values(&self, column: &Column) -> Option<Vec<String>> {
        match (self, column) {
            (Self::Array(items), Column::Item) => Some(items.clone()),
            (Self::Object(items), Column::Key) => Some(items.keys().cloned().collect()),
            (Self::Object(items), Column::Value | Column::Field(_)) => items
                .values()
                .map(|value| match (value, column) {
                    (Cell::Text(value), Column::Value) => Some(value.clone()),
                    (Cell::Fields(fields), Column::Field(key)) => fields.get(key).cloned(),
                    _ => None,
                })
                .collect(),
            _ => None,
        }
    }
}

pub type Exports = Box<[(String, List)]>;

// A constant may be outside the server globs. Record its data without
// treating that module as a source of registrations.
pub fn exports(program: &Program<'_>) -> Exports {
    let mut lists = Vec::new();
    for stmt in &program.body {
        let Statement::ExportDeclaration(export) = stmt else {
            continue;
        };
        let Declaration::VariableDeclaration(vars) = &export.declaration else {
            continue;
        };
        if vars.kind != VariableDeclarationKind::Const {
            continue;
        }
        for var in &vars.declarations {
            if let BindingPattern::BindingIdentifier(id) = &var.id {
                if let Some(list) = var.init.as_ref().and_then(List::read) {
                    lists.push((id.name.to_string(), list));
                }
            }
        }
    }
    lists.into()
}

#[derive(Clone, Debug)]
pub struct ImportedPath {
    pub local: String,
    pub column: Column,
    pub prefix: String,
    pub suffix: String,
}
