use crate::erased_visit_fn::visit_expressions;
use crate::idents::ident_key;
use sqlparser::ast::{DataType, Expr, FunctionArg, FunctionArgExpr, FunctionArguments};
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
                Expr::Cast { expr, data_type: DataType::Regclass, .. } => self.regclass(expr),
                Expr::Cast { data_type: DataType::Custom(name, _), expr, .. } => {
                    let parts = name.0.iter().filter_map(|part| part.as_ident().map(ident_key)).collect::<Vec<_>>();
                    self.contains(&parts)
                        || (matches!(parts.as_slice(), [name] if name == "regclass")
                            || matches!(parts.as_slice(), [schema, name] if schema == "pg_catalog" && name == "regclass"))
                            && self.regclass(expr)
                }
                Expr::Function(call) if call.name.0.last().and_then(|part| part.as_ident())
                    .is_some_and(|name| matches!(ident_key(name).as_str(), "nextval" | "currval" | "setval")) => {
                    matches!(&call.args, FunctionArguments::List(args) if args.args.first().is_some_and(|arg| {
                        matches!(arg, FunctionArg::Unnamed(FunctionArgExpr::Expr(expr)) if self.regclass(expr))
                    }))
                }
                _ => false,
            };
            if affected { ControlFlow::Break(()) } else { ControlFlow::Continue(()) }
        }).is_break()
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

impl FromIterator<(String, String)> for DroppedNames {
    fn from_iter<T: IntoIterator<Item = (String, String)>>(iter: T) -> Self {
        let qualified: BTreeSet<_> = iter.into_iter().collect();
        let bare = qualified.iter().map(|(_, name)| name.clone()).collect();
        Self { qualified, bare }
    }
}
