use super::super::table::Comparison;
use super::super::CatalogConflict;
use super::{function_definition::FunctionDefinition, ObjectOverlay};
use crate::catalog::from_state::{format_data_type, format_relation_key, format_scoped_reference};
use crate::catalog::snapshot::Snapshot;
use no_mistakes_postgres_sql::{
    idents::{ident_key, pg_quote_ident},
    schema_state::format_function_type,
    SchemaFunction, SchemaFunctionKey, SchemaState,
};
use sqlparser::{ast::Statement, dialect::PostgreSqlDialect, parser::Parser};

pub(super) fn reconcile(
    state: &SchemaState,
    scope: Option<&str>,
    sql: &mut Snapshot,
    source: &mut Snapshot,
    conflicts: &mut Vec<CatalogConflict>,
    skipped_objects: &mut super::super::skip::SkippedObjects,
    overlay: &mut ObjectOverlay,
) {
    let parsed_keys = std::sync::OnceLock::new();
    for (key, function) in &state.functions {
        if sql
            .schema
            .as_deref()
            .is_some_and(|selected| key.schema != selected)
            || scope.is_some_and(|selected| key.schema != selected)
        {
            continue;
        }
        let snapshot_key = snapshot_key(key, function, sql.schema.as_deref());
        let Some(baseline) = sql.functions.get_mut(&snapshot_key) else {
            continue;
        };
        let observed_key = identity_key(key, scope, true);
        let candidate = take_candidate(source, &observed_key, scope, &parsed_keys);
        let relation_name = identity_key(key, None, false);
        let start = conflicts.len();
        let mut context = Comparison::new(relation_name, conflicts);
        context.record(
            ("function", None),
            None,
            &function.provenance,
            "presence",
            &true,
            &candidate.is_some(),
        );
        if let Some(candidate) = candidate.as_ref() {
            context.record(
                ("function", None),
                None,
                &function.provenance,
                "definition",
                &FunctionDefinition(&baseline.definition, &key.schema),
                &FunctionDefinition(&candidate.definition, &key.schema),
            );
            context.record(
                ("function", None),
                None,
                &function.provenance,
                "returnsSet",
                &baseline.returns_set,
                &candidate.returns_set,
            );
        }
        if start != context.conflicts_len() {
            skipped_objects.record_object("functions", &snapshot_key);
            overlay.functions.insert(snapshot_key.clone(), candidate);
        }
    }
}

fn take_candidate(
    source: &mut Snapshot,
    observed_key: &str,
    scope: Option<&str>,
    parsed_keys: &std::sync::OnceLock<std::collections::BTreeMap<String, Vec<String>>>,
) -> Option<crate::catalog::snapshot::SnapshotFunction> {
    if let Some(candidate) = source.functions.remove(observed_key) {
        return Some(candidate);
    }
    let parsed = parsed_keys.get_or_init(|| parsed_identity_index(source, scope));
    let key = parsed.get(observed_key)?.first()?.clone();
    source.functions.remove(&key)
}

fn parsed_identity_index(
    source: &Snapshot,
    scope: Option<&str>,
) -> std::collections::BTreeMap<String, Vec<String>> {
    let mut parsed = std::collections::BTreeMap::<String, Vec<String>>::new();
    for key in source.functions.keys() {
        if let Some(identity) = parsed_identity_key(key, scope) {
            parsed.entry(identity).or_default().push(key.clone());
        }
    }
    parsed
}

fn parsed_identity_key(raw_key: &str, scope: Option<&str>) -> Option<String> {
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
        .map(|argument| {
            let argument = format_function_type(&argument.data_type);
            scope
                .filter(|scope| *scope == schema)
                .map(|scope| strip_type_schema(&argument, scope))
                .unwrap_or(argument)
        })
        .collect::<Vec<_>>()
        .join(", ");
    let name = format_scoped_reference(&schema, &name, scope);
    Some(format!("{name}({arguments})"))
}

fn identity_key(key: &SchemaFunctionKey, schema: Option<&str>, strip_schema: bool) -> String {
    let name = format_scoped_reference(&key.schema, &key.name, schema);
    let arguments = key
        .argument_types
        .iter()
        .map(|argument| {
            if strip_schema {
                schema
                    .filter(|schema| *schema == key.schema)
                    .map(|schema| strip_type_schema(argument, schema))
                    .unwrap_or_else(|| argument.clone())
            } else {
                argument.clone()
            }
        })
        .collect::<Vec<_>>()
        .join(", ");
    format!("{name}({arguments})")
}

fn strip_type_schema(argument: &str, schema: &str) -> String {
    let prefix = format!("{}.", pg_quote_ident(schema));
    argument
        .strip_prefix(&prefix)
        .map(str::to_owned)
        .unwrap_or_else(|| argument.to_string())
}

fn snapshot_key(
    key: &SchemaFunctionKey,
    function: &SchemaFunction,
    schema: Option<&str>,
) -> String {
    let name = format_relation_key(&key.schema, &key.name, schema);
    let arguments = function
        .arguments
        .iter()
        .map(|argument| {
            let mut rendered = Vec::new();
            rendered.extend(argument.mode.iter().cloned());
            rendered.extend(argument.name.as_deref().map(pg_quote_ident));
            rendered.push(format_data_type(
                &argument.data_type,
                argument.enum_type.as_ref(),
                schema,
            ));
            rendered.join(" ")
        })
        .collect::<Vec<_>>()
        .join(", ");
    format!("{name}({arguments})")
}
