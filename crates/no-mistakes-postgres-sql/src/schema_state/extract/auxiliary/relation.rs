use super::qualified_name;
use crate::idents::ident_key;
use crate::schema_state::{
    SchemaPolicyCommand as Command, SchemaTriggerMode as Mode, SqlQualifiedName,
    SqlSchemaAuxiliaryEvent as Event, SqlSchemaCreatePolicy, SqlSchemaCreateTrigger,
    SqlSchemaRelationObject as Change,
};
use sqlparser::ast::{
    AlterTableOperation as Op, AlterViewOperation, CreatePolicyCommand, CreatePolicyType,
    Statement, TriggerObject, TriggerObjectKind,
};
use sqlparser::tokenizer::TokenWithSpan;

pub(super) fn extract(statement: &Statement, tokens: &[TokenWithSpan]) -> Option<Event> {
    if let Some((table, is_trigger, name, comment)) = crate::parse::relation_object_comment(tokens)
    {
        let change = if is_trigger {
            Change::CommentTrigger(ident_key(&name), comment)
        } else {
            Change::CommentPolicy(ident_key(&name), comment)
        };
        return Some(event(qualified_name(&table)?, false, false, change));
    }
    let (table, if_exists, change) = match statement {
        Statement::AlterView(view) => {
            return Some(match &view.operation {
                AlterViewOperation::RenameTo { new_name } => Event::RenameView {
                    name: qualified_name(&view.name)?,
                    new: qualified_name(new_name)?.name,
                    materialized: view.materialized,
                    if_exists: view.if_exists,
                    conditional: false,
                },
                AlterViewOperation::SetSchema { schema_name } => Event::SetViewSchema {
                    name: qualified_name(&view.name)?,
                    schema: super::super::ident_parts(schema_name).pop()?,
                    materialized: view.materialized,
                    if_exists: view.if_exists,
                    conditional: false,
                },
                _ => return None,
            });
        }
        Statement::CreateTrigger(trigger) => {
            let mut ast = trigger.clone();
            let exec_body = ast.exec_body.as_mut()?;
            let function = qualified_name(&exec_body.func_desc.name)?;
            if let Some(arguments) = crate::parse::trigger_arguments(tokens) {
                use sqlparser::ast::{DataType, Ident, ObjectName, OperateFunctionArg};
                exec_body.func_desc.args = Some(
                    arguments
                        .into_iter()
                        .map(|argument| OperateFunctionArg {
                            mode: None,
                            name: None,
                            default_expr: None,
                            data_type: DataType::Custom(
                                ObjectName::from(vec![Ident::with_quote('\'', argument)]),
                                Vec::new(),
                            ),
                        })
                        .collect(),
                );
            }
            (
                &trigger.table_name,
                false,
                Change::CreateTrigger(SqlSchemaCreateTrigger {
                    name: qualified_name(&trigger.name)?.name,
                    ast: Box::new(ast),
                    function,
                    referenced_table: trigger
                        .referenced_table_name
                        .as_ref()
                        .and_then(qualified_name),
                    row_level: matches!(
                        trigger.trigger_object,
                        Some(
                            TriggerObjectKind::For(TriggerObject::Row)
                                | TriggerObjectKind::ForEach(TriggerObject::Row)
                        )
                    ),
                    replace: trigger.or_replace,
                }),
            )
        }
        Statement::DropTrigger(drop) => (
            drop.table_name.as_ref()?,
            drop.if_exists,
            Change::DropTrigger(qualified_name(&drop.trigger_name)?.name),
        ),
        Statement::CreatePolicy(policy) => (
            &policy.table_name,
            false,
            Change::CreatePolicy(SqlSchemaCreatePolicy {
                name: ident_key(&policy.name),
                command: match policy.command.as_ref() {
                    None | Some(CreatePolicyCommand::All) => Command::All,
                    Some(CreatePolicyCommand::Select) => Command::Select,
                    Some(CreatePolicyCommand::Insert) => Command::Insert,
                    Some(CreatePolicyCommand::Update) => Command::Update,
                    Some(CreatePolicyCommand::Delete) => Command::Delete,
                },
                permissive: policy.policy_type != Some(CreatePolicyType::Restrictive),
                roles: policy
                    .to
                    .as_ref()
                    .map(|roles| roles.iter().map(ToString::to_string).collect())
                    .unwrap_or_else(|| vec!["PUBLIC".into()]),
                using: policy.using.clone().map(Box::new),
                with_check: policy.with_check.clone().map(Box::new),
            }),
        ),
        Statement::AlterPolicy(policy) => (
            &policy.table_name,
            false,
            Change::AlterPolicy(ident_key(&policy.name), Box::new(policy.operation.clone())),
        ),
        Statement::DropPolicy(drop) => (
            &drop.table_name,
            drop.if_exists,
            Change::DropPolicy(ident_key(&drop.name)),
        ),
        _ => return None,
    };
    Some(event(qualified_name(table)?, if_exists, false, change))
}

pub(in crate::schema_state::extract) fn alter(
    table: &SqlQualifiedName,
    if_exists: bool,
    only: bool,
    op: &Op,
) -> Option<Event> {
    let (name, mode) = match op {
        Op::EnableTrigger { name } => (name, Mode::Origin),
        Op::DisableTrigger { name } => (name, Mode::Disabled),
        Op::EnableAlwaysTrigger { name } => (name, Mode::Always),
        Op::EnableReplicaTrigger { name } => (name, Mode::Replica),
        Op::EnableRowLevelSecurity
        | Op::DisableRowLevelSecurity
        | Op::ForceRowLevelSecurity
        | Op::NoForceRowLevelSecurity => {
            return Some(event(
                table.clone(),
                if_exists,
                only,
                Change::RowSecurity {
                    forced: matches!(op, Op::ForceRowLevelSecurity | Op::NoForceRowLevelSecurity),
                    value: matches!(op, Op::EnableRowLevelSecurity | Op::ForceRowLevelSecurity),
                },
            ));
        }
        _ => return None,
    };
    let name = if name.quote_style.is_none()
        && (name.value.eq_ignore_ascii_case("all") || name.value.eq_ignore_ascii_case("user"))
    {
        None
    } else {
        Some(ident_key(name))
    };
    Some(event(
        table.clone(),
        if_exists,
        only,
        Change::TriggerMode { name, mode },
    ))
}

fn event(table: SqlQualifiedName, if_exists: bool, only: bool, change: Change) -> Event {
    Event::Relation {
        table,
        if_exists,
        only,
        change: Box::new(change),
    }
}

pub(in crate::schema_state::extract) fn qualified_fact(
    name: crate::source::PostgresSqlName,
) -> Option<SqlQualifiedName> {
    let mut parts = name.parts.into_iter().rev().map(|part| part.identity);
    Some(SqlQualifiedName {
        name: parts.next()?,
        schema: parts.next(),
    })
}
