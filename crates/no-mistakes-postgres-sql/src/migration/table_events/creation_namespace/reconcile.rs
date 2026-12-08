use super::{schema_value, set_config};
use crate::idents::{ident_key, object_name_identity};
use crate::migration::dynamic::DynamicSql;
use crate::types::SqlCreationNamespace;
use sqlparser::ast::{ContextModifier, DiscardObject, Expr, Reset, Set, Statement};

#[derive(Clone)]
pub(crate) struct SearchPathOp {
    pub(crate) source_order: Vec<usize>,
    pub(crate) position: (usize, usize),
    pub(crate) kind: SearchPathOpKind,
}

#[derive(Clone)]
pub(crate) enum SearchPathOpKind {
    Assign {
        schema: SqlCreationNamespace,
        local: bool,
    },
    Begin,
    ImplicitBegin,
    ImplicitEnd,
    Commit {
        chain: bool,
    },
    Rollback {
        chain: bool,
    },
    Savepoint(String),
    ReleaseSavepoint(String),
    RollbackToSavepoint(String),
}

pub(super) fn parse_ops(statement: &Statement, procedural_body: bool) -> Vec<SearchPathOpKind> {
    match statement {
        Statement::Set(Set::SingleAssignment {
            variable,
            values,
            scope,
            ..
        }) if object_name_identity(variable) == "search_path" => {
            let schema = match values.as_slice() {
                [Expr::Identifier(ident)]
                    if ident.quote_style.is_none()
                        && ident.value.eq_ignore_ascii_case("default") =>
                {
                    SqlCreationNamespace::Ambient
                }
                [value] => schema_value(value).map_or(
                    SqlCreationNamespace::Unresolved,
                    SqlCreationNamespace::Single,
                ),
                [] => SqlCreationNamespace::Unresolved,
                values => values
                    .iter()
                    .map(schema_value)
                    .collect::<Option<Vec<_>>>()
                    .map_or(
                        SqlCreationNamespace::Unresolved,
                        SqlCreationNamespace::Ordered,
                    ),
            };
            vec![SearchPathOpKind::Assign {
                schema,
                local: *scope == Some(ContextModifier::Local),
            }]
        }
        Statement::Reset(reset)
            if matches!(&reset.reset, Reset::ALL)
                || matches!(&reset.reset, Reset::ConfigurationParameter(name)
                    if object_name_identity(name) == "search_path") =>
        {
            vec![SearchPathOpKind::Assign {
                schema: SqlCreationNamespace::Ambient,
                local: false,
            }]
        }
        Statement::Discard {
            object_type: DiscardObject::ALL,
        } => vec![SearchPathOpKind::Assign {
            schema: SqlCreationNamespace::Ambient,
            local: false,
        }],
        Statement::StartTransaction { begin, .. } if !(procedural_body && *begin) => {
            vec![SearchPathOpKind::Begin]
        }
        Statement::Commit { end, chain, .. } if !(procedural_body && *end) => {
            vec![SearchPathOpKind::Commit { chain: *chain }]
        }
        Statement::Rollback {
            chain,
            savepoint: None,
            ..
        } => vec![SearchPathOpKind::Rollback { chain: *chain }],
        Statement::Savepoint { name } => vec![SearchPathOpKind::Savepoint(ident_key(name))],
        Statement::ReleaseSavepoint { name } => {
            vec![SearchPathOpKind::ReleaseSavepoint(ident_key(name))]
        }
        Statement::Rollback {
            savepoint: Some(name),
            ..
        } => vec![SearchPathOpKind::RollbackToSavepoint(ident_key(name))],
        _ => set_config::extract_ops(statement),
    }
}

pub(in crate::migration) fn remap_ops(
    ops: &mut [SearchPathOp],
    dynamic: &DynamicSql,
    outer_pos: (usize, usize),
    exec_pos: (usize, usize),
) {
    for op in ops {
        let mut order = dynamic.source_order.clone();
        order.extend(&op.source_order);
        op.source_order = order;
        if dynamic.execution_origin.is_some() {
            op.position = exec_pos;
        } else {
            let mapped_line = dynamic.source_line(op.position.0);
            let mapped_col = if mapped_line == outer_pos.0 {
                outer_pos.1 + op.position.1.saturating_sub(1)
            } else {
                op.position.1
            };
            op.position = (mapped_line, mapped_col);
        }
    }
}
