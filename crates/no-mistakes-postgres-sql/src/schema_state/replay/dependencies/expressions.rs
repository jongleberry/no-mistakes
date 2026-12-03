use crate::erased_visit_fn::visit_expressions;
use crate::idents::ident_key;
use sqlparser::ast::{DataType, Expr, Function, FunctionArg, FunctionArgExpr, FunctionArguments};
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

    fn regclass(&self, expr: &Expr) -> bool {
        match crate::idents::unwrap_expr(expr) {
            Expr::Value(value) => value
                .clone()
                .into_string()
                .is_none_or(|name| self.contains(&crate::decoded_parts(&name))),
            // Recurse into nested casts via the expression visitor.
            Expr::Cast { .. } => false,
            _ => true,
        }
    }
}

fn relation_argument(call: &Function) -> Option<&Expr> {
    let mut name = call
        .name
        .0
        .iter()
        .rev()
        .filter_map(|part| part.as_ident())
        .map(ident_key);
    let function = name.next()?;
    let sequence = matches!(function.as_str(), "nextval" | "currval" | "setval");
    let catalog = name
        .next()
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
    let FunctionArguments::List(args) = &call.args else {
        return None;
    };
    if let FunctionArg::Unnamed(FunctionArgExpr::Expr(expr)) = args.args.first()? {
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
