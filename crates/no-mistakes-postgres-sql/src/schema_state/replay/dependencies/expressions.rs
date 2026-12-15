use crate::erased_visit_fn::visit_expressions;
use crate::idents::ident_key;
use crate::schema_state::{SchemaCoverageCategory as Cat, SchemaProvenance, SchemaRelation};
use sqlparser::ast::{
    DataType, Expr, Function, FunctionArg, FunctionArgExpr, FunctionArguments, ObjectName,
};
use std::collections::BTreeSet;
use std::ops::ControlFlow;

pub(super) struct DroppedNames {
    qualified: BTreeSet<(String, String)>,
    bare: BTreeSet<String>,
}

impl DroppedNames {
    pub(super) fn contains_qualified(&self, name: &(String, String)) -> bool {
        self.qualified.contains(name)
    }

    pub(super) fn contains(&self, parts: &[String]) -> bool {
        match parts {
            [name] => self.bare.contains(name),
            [.., schema, name] => self.qualified.contains(&(schema.clone(), name.clone())),
            [] => false,
        }
    }

    pub(super) fn invalidate_relation(
        &self,
        rel: &mut SchemaRelation,
        reason: &str,
        at: &SchemaProvenance,
    ) -> bool {
        if rel.columns.iter().any(|col| {
            col.default_ast
                .as_ref()
                .is_some_and(|ast| self.affects_default(ast, &col.data_type))
                || col
                    .generated_ast
                    .as_ref()
                    .is_some_and(|ast| self.affects(ast))
        }) {
            rel.coverage.mark_unknown(Cat::Columns, reason, at);
        }
        if rel.check_constraints.values().any(|check| {
            check
                .expression
                .as_ref()
                .is_some_and(|ast| self.affects(ast))
        }) {
            rel.coverage.mark_unknown(Cat::Constraints, reason, at);
        }
        if rel.indexes.values().any(|index| {
            index.ast.as_ref().is_some_and(|ast| {
                ast.predicate
                    .as_ref()
                    .is_some_and(|predicate| self.affects(predicate))
                    || ast.columns.iter().any(|col| self.affects(&col.column.expr))
            })
        }) {
            rel.mark_unknown(Cat::Indexes, reason, at);
            return true;
        }
        false
    }

    pub(super) fn affects(&self, expr: &Expr) -> bool {
        visit_expressions(expr, |node| {
            let affected = match node {
                Expr::Cast {
                    expr, data_type, ..
                } => self.cast(expr, data_type),
                Expr::TypedString(typed) => {
                    self.cast(&Expr::Value(typed.value.clone()), &typed.data_type)
                }
                Expr::Function(call) => {
                    relation_argument(call).is_some_and(|argument| self.regclass(argument))
                }
                _ => false,
            };
            if affected {
                ControlFlow::Break(())
            } else {
                ControlFlow::Continue(())
            }
        })
        .is_break()
    }

    fn cast(&self, expr: &Expr, data_type: &DataType) -> bool {
        match data_type {
            DataType::Regclass => self.regclass(expr),
            DataType::Custom(name, _) => {
                let parts = name
                    .0
                    .iter()
                    .filter_map(|part| part.as_ident().map(ident_key))
                    .collect::<Vec<_>>();
                self.contains(&parts)
                    || (matches!(parts.as_slice(), [name] if name == "regclass")
                        || matches!(parts.as_slice(), [schema, name] if schema == "pg_catalog" && name == "regclass"))
                        && self.regclass(expr)
            }
            _ => crate::schema_state::pg_type::array_element(data_type)
                .is_some_and(|element| self.cast(expr, element)),
        }
    }

    pub(super) fn affects_default(&self, expr: &Expr, data_type: &str) -> bool {
        self.affects(expr) || implicit_regclass(data_type, expr) && self.regclass(expr)
    }

    fn regclass(&self, expr: &Expr) -> bool {
        match crate::idents::unwrap_expr(expr) {
            Expr::Value(value) if matches!(value.value, sqlparser::ast::Value::Null) => false,
            Expr::Value(value) => value.clone().into_string().is_none_or(|name| {
                name.trim().parse::<u32>().is_ok() || self.contains(&crate::decoded_parts(&name))
            }),
            // Recurse into nested casts via the expression visitor.
            Expr::Cast { .. } => false,
            _ => true,
        }
    }
}

fn implicit_regclass(data_type: &str, expr: &Expr) -> bool {
    if !matches!(crate::idents::unwrap_expr(expr), Expr::Value(_)) {
        return false;
    }
    let parts = crate::decoded_parts(data_type);
    match parts.as_slice() {
        [name] => name == "regclass",
        [schema, name] => schema == "pg_catalog" && name == "regclass",
        _ => false,
    }
}

pub(in crate::schema_state::replay) fn relation_argument(call: &Function) -> Option<&Expr> {
    let FunctionArguments::List(args) = &call.args else {
        return None;
    };
    if !args.clauses.is_empty() {
        return None;
    }
    relation_name_argument(&call.name, &args.args)
}

pub(in crate::schema_state::replay) fn relation_name_argument<'a>(
    object_name: &ObjectName,
    args: &'a [FunctionArg],
) -> Option<&'a Expr> {
    let mut name = object_name
        .0
        .iter()
        .rev()
        .filter_map(|part| part.as_ident())
        .map(ident_key);
    let function = name.next()?;
    let sequence = matches!(function.as_str(), "nextval" | "currval" | "setval");
    let schema = name.next();
    if function == "regclass" && schema.as_deref() == Some("pg_catalog") {
        let [FunctionArg::Unnamed(FunctionArgExpr::Expr(expr))] = args else {
            return None;
        };
        return Some(expr);
    }
    let catalog = schema
        .as_deref()
        .is_none_or(|schema| schema == "pg_catalog");
    let size_or_storage = matches!(
        function.as_str(),
        "pg_relation_size"
            | "pg_table_size"
            | "pg_indexes_size"
            | "pg_total_relation_size"
            | "pg_relation_filenode"
            | "pg_relation_filepath"
    );
    if !sequence && !(catalog && size_or_storage) {
        return None;
    }
    if let FunctionArg::Unnamed(FunctionArgExpr::Expr(expr)) = args.first()? {
        Some(expr)
    } else {
        None
    }
}

impl FromIterator<(String, String)> for DroppedNames {
    fn from_iter<T: IntoIterator<Item = (String, String)>>(iter: T) -> Self {
        let qualified: BTreeSet<_> = iter.into_iter().collect();
        let bare = qualified.iter().map(|(_, name)| name.clone()).collect();
        Self { qualified, bare }
    }
}
