use super::qualified_name;
use crate::idents::ident_key;
use crate::schema_state::{
    SqlQualifiedName, SqlSchemaAuxiliaryEvent as Event, SqlSchemaCreateFunction,
    SqlSchemaCreateView, SqlSchemaFunctionRef,
};
use sqlparser::ast::{
    AlterTypeOperation, CommentObject, DropBehavior, FunctionReturnType, ObjectType, Statement,
    UserDefinedTypeRepresentation,
};
use sqlparser::tokenizer::TokenWithSpan;

mod domains;
pub(super) mod relation;
mod routine;
use routine::{argument_types, function_refs, function_types, project_arguments};

pub(super) fn events(statement: &Statement, tokens: &[TokenWithSpan]) -> Vec<Event> {
    if let Some(event) =
        relation::extract(statement, tokens).or_else(|| domains::extract(statement))
    {
        return vec![event];
    }
    let event = match statement {
        Statement::CreateView(view) => qualified_name(&view.name).map(|name| {
            let tables = crate::statements::TableTokenIndex::from_iter(tokens);
            let dependencies =
                crate::source::ddl::schema_dependencies(view.query.as_ref(), &tables, None);
            Event::CreateView(SqlSchemaCreateView {
                name,
                query: view.query.clone(),
                column_aliases: view
                    .columns
                    .iter()
                    .map(|column| column.name.clone())
                    .collect(),
                relations: dependencies
                    .relations
                    .into_iter()
                    .filter_map(qualified_fact)
                    .collect(),
                functions: function_refs(dependencies.functions),
                dependencies_complete: dependencies.complete,
                materialized: view.materialized,
                temporary: view.temporary,
                replace: view.or_replace,
                conditional: false,
            })
        }),
        Statement::CreateType {
            name,
            representation,
        } => qualified_name(name).map(|name| match representation {
            Some(UserDefinedTypeRepresentation::Enum { labels }) => Event::CreateEnum {
                name,
                values: labels.iter().map(|label| label.value.clone()).collect(),
            },
            _ => Event::CreateUnmodeledType { name },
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
            let (argument_and_result_types, signature_type_names) = function_types(function);
            Event::CreateFunction(SqlSchemaCreateFunction {
                target: SqlSchemaFunctionRef {
                    name,
                    argument_types: Some(argument_types(function.args.as_deref().unwrap_or(&[]))),
                    count_star: false,
                    argument_count: None,
                    unsupported_count_syntax: false,
                },
                definition: function.to_string(),
                arguments: project_arguments(function.args.as_deref().unwrap_or(&[])),
                defaulted_inputs: routine::defaulted_inputs(function),
                argument_and_result_types,
                signature_type_names,
                body_type_names: expressions.type_names,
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
                            count_star: false,
                            argument_count: None,
                            unsupported_count_syntax: false,
                        },
                        if_exists: drop.if_exists,
                        cascade: drop.drop_behavior == Some(DropBehavior::Cascade),
                    })
                })
                .collect();
        }
        Statement::Drop {
            object_type,
            names,
            if_exists,
            cascade,
            ..
        } => {
            return names
                .iter()
                .filter_map(qualified_name)
                .filter_map(|name| match object_type {
                    ObjectType::View | ObjectType::MaterializedView => Some(Event::DropView {
                        handler_free: false,
                        name,
                        materialized: *object_type == ObjectType::MaterializedView,
                        if_exists: *if_exists,
                        cascade: *cascade,
                        conditional: false,
                    }),
                    ObjectType::Type => Some(Event::DropType {
                        name,
                        if_exists: *if_exists,
                        cascade: *cascade,
                    }),
                    _ => None,
                })
                .collect();
        }
        Statement::Comment {
            object_type,
            object_name,
            comment,
            ..
        } if matches!(
            object_type,
            CommentObject::View
                | CommentObject::MaterializedView
                | CommentObject::Type
                | CommentObject::Function
                | CommentObject::Index
                | CommentObject::Sequence
        ) =>
        {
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

pub(super) fn qualified_fact(name: crate::source::PostgresSqlName) -> Option<SqlQualifiedName> {
    let mut parts = name.parts.into_iter().rev().map(|part| part.identity);
    Some(SqlQualifiedName {
        name: parts.next()?,
        schema: parts.next(),
    })
}
