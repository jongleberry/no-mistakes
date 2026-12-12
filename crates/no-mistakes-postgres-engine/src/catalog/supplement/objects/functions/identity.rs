use crate::catalog::from_state::format_scoped_reference;
use crate::catalog::snapshot::{Snapshot, SnapshotFunction};
use no_mistakes_postgres_sql::{
    idents::{ident_key, pg_quote_ident},
    schema_state::{format_function_type, is_catalog_builtin_type_name},
    SchemaFunctionKey, SchemaState,
};
use sqlparser::{
    ast::{ArrayElemTypeDef, DataType, Ident, Statement},
    dialect::PostgreSqlDialect,
    parser::Parser,
};
use std::collections::BTreeMap;

pub(super) fn take_candidate(
    source: &mut Snapshot,
    observed_key: &str,
    scope: Option<&str>,
    state: &SchemaState,
    parsed_keys: &std::sync::OnceLock<BTreeMap<String, Vec<String>>>,
) -> Option<SnapshotFunction> {
    if let Some(candidate) = source.functions.remove(observed_key) {
        return Some(candidate);
    }
    let parsed = parsed_keys.get_or_init(|| parsed_identity_index(source, scope, state));
    let [key] = parsed.get(observed_key)?.as_slice() else {
        return None;
    };
    source.functions.remove(key)
}

fn parsed_identity_index(
    source: &Snapshot,
    scope: Option<&str>,
    state: &SchemaState,
) -> BTreeMap<String, Vec<String>> {
    canonical_identity_index(&source.functions, scope, state)
}

/// Index function keys by canonical identity (types only, no argument names),
/// so a catalog key spelled with declared argument names matches the replay
/// identity PostgreSQL uses to distinguish overloads. Several raw keys can
/// share one identity when a replay-spelled and a catalog-spelled key describe
/// the same routine; callers accept only unambiguous matches.
pub(in crate::catalog) fn canonical_identity_index(
    functions: &BTreeMap<String, SnapshotFunction>,
    scope: Option<&str>,
    state: &SchemaState,
) -> BTreeMap<String, Vec<String>> {
    let mut parsed = BTreeMap::<String, Vec<String>>::new();
    for key in functions.keys() {
        if let Some(identity) = parsed_identity_key(key, scope, state) {
            parsed.entry(identity).or_default().push(key.clone());
        }
    }
    parsed
}

fn parsed_identity_key(raw_key: &str, scope: Option<&str>, state: &SchemaState) -> Option<String> {
    let sql = format!("CREATE FUNCTION {raw_key} RETURNS integer");
    let statements = Parser::parse_sql(&PostgreSqlDialect {}, &sql).ok()?;
    let [Statement::CreateFunction(function)] = statements.as_slice() else {
        return None;
    };
    let parts = function
        .name
        .0
        .iter()
        .filter_map(|part| part.as_ident().map(ident_key))
        .collect::<Vec<_>>();
    let (schema, name) = match parts.as_slice() {
        [name] => (scope.unwrap_or("public").to_string(), name.clone()),
        [schema, name] => (schema.clone(), name.clone()),
        _ => return None,
    };
    let arguments = function
        .args
        .as_deref()
        .unwrap_or(&[])
        .iter()
        .filter(|argument| argument.mode != Some(sqlparser::ast::ArgMode::Out))
        .map(|argument| argument_identity(&argument.data_type, &schema, state))
        .collect::<Vec<_>>()
        .join(", ");
    let name = format_scoped_reference(&schema, &name, scope);
    Some(format!("{name}({arguments})"))
}

pub(in crate::catalog) fn migration_identity_key(
    key: &SchemaFunctionKey,
    schema: Option<&str>,
) -> String {
    let name = format_scoped_reference(&key.schema, &key.name, schema);
    format!("{name}({})", key.argument_types.join(", "))
}

pub(super) fn identity_key(key: &SchemaFunctionKey, schema: Option<&str>) -> String {
    let name = format_scoped_reference(&key.schema, &key.name, schema);
    format!("{name}({})", key.argument_types.join(", "))
}

fn argument_identity(data_type: &DataType, schema: &str, state: &SchemaState) -> String {
    let rendered = format_function_type(data_type);
    let Some(ident) = unqualified_custom_scalar(data_type) else {
        return rendered;
    };
    let name = ident_key(ident);
    let array = if rendered.ends_with("[]") { "[]" } else { "" };
    let key = (schema.to_string(), name.clone());
    if is_catalog_builtin_type_name(&name)
        || !(state.enums.contains_key(&key) || state.relations.contains_key(&key))
    {
        if is_serial_spelling(&name) {
            return format!("{}{array}", pg_quote_ident(&name));
        }
        return rendered;
    }
    format!(
        "{}.{}{array}",
        pg_quote_ident(schema),
        pg_quote_ident(&name)
    )
}

fn is_serial_spelling(name: &str) -> bool {
    matches!(
        name,
        "serial" | "serial4" | "bigserial" | "serial8" | "smallserial" | "serial2"
    )
}

fn unqualified_custom_scalar(data_type: &DataType) -> Option<&Ident> {
    match data_type {
        DataType::Array(
            ArrayElemTypeDef::SquareBracket(inner, _)
            | ArrayElemTypeDef::AngleBracket(inner)
            | ArrayElemTypeDef::Parenthesis(inner)
            | ArrayElemTypeDef::ParenthesisNotNull(inner)
            | ArrayElemTypeDef::Qualified(inner, _),
        ) => unqualified_custom_scalar(inner),
        DataType::Custom(name, _) if name.0.len() == 1 => name.0[0].as_ident(),
        _ => None,
    }
}
