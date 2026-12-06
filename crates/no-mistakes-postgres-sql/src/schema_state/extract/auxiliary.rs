use super::qualified_name;
use crate::idents::ident_key;
use crate::schema_state::{
    SqlQualifiedName, SqlSchemaAuxiliaryEvent as Event, SqlSchemaCreateFunction,
    SqlSchemaFunctionRef,
};
use sqlparser::ast::{
    AlterTypeOperation, CommentObject, DropBehavior, FunctionReturnType, ObjectType, Statement,
    UserDefinedTypeRepresentation,
};
use sqlparser::tokenizer::TokenWithSpan;

mod routine;
use routine::{argument_types, function_refs, function_types, project_arguments};

pub(super) fn events(statement: &Statement, tokens: &[TokenWithSpan]) -> Vec<Event> {
    let event = match statement {
        Statement::CreateType {
            name,
            representation: Some(UserDefinedTypeRepresentation::Enum { labels }),
        } => qualified_name(name).map(|name| Event::CreateEnum {
            name,
            values: labels.iter().map(|label| label.value.clone()).collect(),
        }),
        Statement::AlterType(alter) => match &alter.operation {
            AlterTypeOperation::AddValue(change) => {
                qualified_name(&alter.name).map(|name| Event::AddEnumValue {
                    name,
                    change: change.clone(),
                })
            }
            AlterTypeOperation::RenameValue(change) => {
                qualified_name(&alter.name).map(|name| Event::RenameEnumValue {
                    name,
                    change: change.clone(),
                })
            }
            _ => None,
        },
        Statement::CreateFunction(function) => qualified_name(&function.name).map(|name| {
            let tables = crate::statements::TableTokenIndex::from_iter(tokens);
            let dependencies = routine::body_dependencies(function, &tables);
            let expressions = routine::expression_dependencies(function);
            Event::CreateFunction(SqlSchemaCreateFunction {
                target: SqlSchemaFunctionRef {
                    name,
                    argument_types: Some(argument_types(function.args.as_deref().unwrap_or(&[]))),
                },
                definition: function.to_string(),
                arguments: project_arguments(function.args.as_deref().unwrap_or(&[])),
                argument_and_result_types: function_types(function),
                body: function
                    .function_body
                    .as_ref()
                    .map(crate::source::ddl::body_sql),
                body_calls: function_refs(dependencies.functions)
                    .into_iter()
                    .chain(expressions.routines)
                    .collect(),
                body_calls_incomplete: expressions.routines_incomplete,
                body_types: expressions.types,
                body_relations: dependencies
                    .relations
                    .into_iter()
                    .filter_map(qualified_fact)
                    .chain(expressions.relations)
                    .collect(),
                body_relations_complete: dependencies.complete,
                language: function.language.as_ref().map(ident_key),
                returns_set: matches!(
                    function.return_type,
                    Some(
                        FunctionReturnType::SetOf(_)
                            | FunctionReturnType::DataType(sqlparser::ast::DataType::Table(_))
                    )
                ),
                replace: function.or_replace,
            })
        }),
        Statement::AlterFunction(alter) => routine::rename(alter),
        Statement::DropFunction(drop) => {
            return drop
                .func_desc
                .iter()
                .filter_map(|target| {
                    Some(Event::DropFunction {
                        target: SqlSchemaFunctionRef {
                            name: qualified_name(&target.name)?,
                            argument_types: target.args.as_deref().map(argument_types),
                        },
                        if_exists: drop.if_exists,
                        cascade: drop.drop_behavior == Some(DropBehavior::Cascade),
                    })
                })
                .collect();
        }
        Statement::Drop {
            object_type: ObjectType::Type,
            names,
            if_exists,
            cascade,
            ..
        } => {
            return names
                .iter()
                .filter_map(qualified_name)
                .map(|name| Event::DropType {
                    name,
                    if_exists: *if_exists,
                    cascade: *cascade,
                })
                .collect();
        }
        Statement::Comment {
            object_type,
            object_name,
            comment,
            ..
        } if matches!(object_type, CommentObject::Type | CommentObject::Function) => {
            qualified_name(object_name).map(|name| Event::Comment {
                object_type: *object_type,
                name,
                argument_types: crate::parse::comment_function_signature(tokens)
                    .and_then(|desc| desc.args.as_deref().map(argument_types)),
                comment: comment.clone(),
            })
        }
        _ => None,
    };
    event.into_iter().collect()
}

fn qualified_fact(name: crate::source::PostgresSqlName) -> Option<SqlQualifiedName> {
    let mut parts = name.parts.into_iter().rev().map(|part| part.identity);
    Some(SqlQualifiedName {
        name: parts.next()?,
        schema: parts.next(),
    })
}
