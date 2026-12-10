use super::super::row_security::{CatalogRowSecurity, PolicyCommand};
use super::super::snapshot::{SnapshotEnum, SnapshotFunction, SnapshotTrigger, SnapshotView};
use super::objects::convert_index;
use super::quote::format_relation_key;
use no_mistakes_postgres_sql::SchemaFunction;
use no_mistakes_postgres_sql::{
    idents::pg_quote_ident, schema_state::is_catalog_builtin_type_name, SchemaPolicyCommand,
    SchemaRelation, SchemaRelationKind, SchemaState, SchemaTriggerMode,
};
use std::collections::BTreeMap;

pub(super) fn functions(
    state: &SchemaState,
    schema: Option<&str>,
) -> (BTreeMap<String, SnapshotFunction>, bool) {
    let mut all_proven = true;
    let functions = state
        .functions
        .iter()
        .filter(|(key, _)| schema.is_none_or(|schema| schema == key.schema))
        .filter_map(|(key, function)| {
            if !function.has_proven_definition() {
                all_proven = false;
                return None;
            }
            Some((
                function_key(key, function, schema),
                SnapshotFunction {
                    definition: function.definition.clone(),
                    returns_set: Some(function.returns_set),
                },
            ))
        })
        .collect();
    (functions, all_proven)
}

pub(in crate::catalog) fn function_key(
    key: &no_mistakes_postgres_sql::SchemaFunctionKey,
    function: &no_mistakes_postgres_sql::SchemaFunction,
    schema: Option<&str>,
) -> String {
    let name = format_relation_key(&key.schema, &key.name, schema);
    let arguments = format_function_arguments(function, schema);
    format!("{name}({arguments})")
}

pub(super) fn enums(
    state: &SchemaState,
    schema: Option<&str>,
) -> (BTreeMap<String, SnapshotEnum>, bool) {
    let imported = state
        .relations
        .values()
        .filter(|relation| schema.is_none_or(|schema| schema == relation.schema))
        .filter(|relation| relation.view.is_none())
        .filter(|relation| relation.coverage.columns.is_proven())
        .flat_map(|relation| {
            relation
                .columns
                .iter()
                .filter_map(|column| column.enum_type.as_ref())
        })
        .collect::<std::collections::BTreeSet<_>>();
    let mut all_proven = true;
    let enums = state
        .enums
        .iter()
        .filter(|(key, _)| schema.is_none_or(|schema| key.0 == schema) || imported.contains(key))
        .filter_map(|((owner, name), entry)| {
            if !entry.has_proven_values() {
                all_proven = false;
                return None;
            }
            Some((
                super::quote::format_reference(owner, name, schema),
                SnapshotEnum {
                    values: entry.values.clone(),
                },
            ))
        })
        .collect();
    (enums, all_proven)
}

pub(super) fn view(rel: &SchemaRelation, schema: Option<&str>) -> Option<SnapshotView> {
    let materialized = rel.kind == SchemaRelationKind::MaterializedView;
    let view = rel
        .view
        .as_ref()
        .filter(|view| materialized || view.has_proven_presence())?;
    let definition = if view.has_proven_definition() {
        view.definition.clone()
    } else {
        String::new()
    };
    let indexes = rel.coverage.indexes.is_proven().then(|| {
        rel.indexes
            .values()
            .map(|index| (pg_quote_ident(&index.name), convert_index(index)))
            .collect()
    });
    Some(SnapshotView {
        columns: rel.coverage.columns.is_proven().then(|| {
            rel.columns
                .iter()
                .enumerate()
                .map(|(index, column)| {
                    (
                        column.name.clone(),
                        super::super::CatalogViewColumn {
                            ordinal_position: (index + 1) as u32,
                            data_type: super::objects::format_data_type(
                                &column.data_type,
                                column.enum_type.as_ref(),
                                schema.filter(|_| {
                                    column
                                        .enum_type
                                        .as_ref()
                                        .is_none_or(|(_, name)| !is_catalog_builtin_type_name(name))
                                }),
                            ),
                        },
                    )
                })
                .collect()
        }),
        materialized,
        definition,
        indexes,
        comment: rel.comment.clone(),
    })
}

pub(super) fn triggers(rel: &SchemaRelation) -> BTreeMap<String, SnapshotTrigger> {
    rel.triggers
        .iter()
        .filter(|(_, trigger)| {
            rel.coverage.triggers.is_proven()
                && matches!(
                    trigger.mode,
                    SchemaTriggerMode::Origin | SchemaTriggerMode::Always
                )
        })
        .map(|(name, trigger)| {
            (
                pg_quote_ident(name),
                SnapshotTrigger {
                    definition: trigger.definition.clone(),
                    parsed: super::super::trigger::ParsedTrigger::from_schema(trigger),
                },
            )
        })
        .collect()
}

pub(super) fn row_security(rel: &SchemaRelation) -> Option<CatalogRowSecurity> {
    rel.coverage.rls.is_proven().then(|| CatalogRowSecurity {
        enabled: rel.row_security_enabled,
        forced: rel.row_security_forced,
        policies: rel
            .policies
            .iter()
            .map(|(name, policy)| {
                let command = match policy.command {
                    SchemaPolicyCommand::All => PolicyCommand::All,
                    SchemaPolicyCommand::Select => PolicyCommand::Select,
                    SchemaPolicyCommand::Insert => PolicyCommand::Insert,
                    SchemaPolicyCommand::Update => PolicyCommand::Update,
                    SchemaPolicyCommand::Delete => PolicyCommand::Delete,
                };
                (pg_quote_ident(name), command)
            })
            .collect(),
    })
}

pub(in crate::catalog) fn format_function_arguments(
    function: &SchemaFunction,
    schema: Option<&str>,
) -> String {
    function
        .arguments
        .iter()
        .enumerate()
        .map(|(position, arg)| {
            let mut rendered = Vec::new();
            rendered.extend(arg.mode.iter().cloned());
            rendered.extend(arg.name.as_deref().map(pg_quote_ident));
            let object_type = function
                .signature_type_identities()
                .get(position)
                .cloned()
                .flatten();
            rendered.push(super::objects::format_signature_data_type(
                &arg.data_type,
                arg.enum_type.as_ref(),
                object_type.as_ref(),
                schema,
            ));
            rendered.join(" ")
        })
        .collect::<Vec<_>>()
        .join(", ")
}
