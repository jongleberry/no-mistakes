use super::super::{EmbeddedSqlCall, EmbeddedSqlOptions};
use rustpython_parser::{
    ast::{Expr, Stmt, WithItem},
    Parse, ParseError,
};
use std::path::Path;

mod calls;
mod expressions;
mod names;
use names::{Binding, Scope};

pub(super) fn supports(path: &Path, profile: &EmbeddedSqlOptions) -> bool {
    path.extension().is_some_and(|extension| extension == "py")
        && profile.import_specifier == "psycopg"
        && profile.executor_names.iter().any(|name| name == "execute")
}

pub(super) fn extract(source: &str) -> Result<Vec<EmbeddedSqlCall>, ParseError> {
    let body = rustpython_parser::ast::Suite::parse(source, "<source>")?;
    let mut collector = Collector {
        source,
        calls: Vec::new(),
    };
    collector.statements(&body, &mut Scope::new());
    Ok(collector.calls)
}

struct Collector<'a> {
    source: &'a str,
    calls: Vec<EmbeddedSqlCall>,
}

impl Collector<'_> {
    fn statements(&mut self, statements: &[Stmt], names: &mut Scope) {
        for statement in statements {
            match statement {
                Stmt::Import(import) => names::import(names, &import.names, false, false),
                Stmt::ImportFrom(import) => names::import(
                    names,
                    &import.names,
                    true,
                    import.level.is_none_or(|level| level.to_u32() == 0)
                        && import
                            .module
                            .as_ref()
                            .is_some_and(|module| module.as_str() == "psycopg"),
                ),
                Stmt::Assign(assign) => {
                    self.expression(&assign.value, names);
                    let binding = names::resolve(&assign.value, names);
                    for target in &assign.targets {
                        names::assign(names, target, binding);
                    }
                }
                Stmt::AnnAssign(assign) => {
                    let binding = assign.value.as_ref().and_then(|value| {
                        self.expression(value, names);
                        names::resolve(value, names)
                    });
                    names::assign(names, &assign.target, binding);
                }
                Stmt::Expr(statement) => self.expression(&statement.value, names),
                Stmt::Return(statement) => {
                    if let Some(value) = &statement.value {
                        self.expression(value, names);
                    }
                    break;
                }
                Stmt::With(statement) => {
                    self.with_block(&statement.items, &statement.body, names);
                }
                Stmt::ClassDef(class) => {
                    names.remove(class.name.as_str());
                    self.statements(&class.body, &mut Scope::new());
                }
                Stmt::FunctionDef(function) => {
                    names.remove(function.name.as_str());
                    self.statements(&function.body, &mut Scope::new());
                }
                Stmt::AsyncFunctionDef(function) => {
                    names.remove(function.name.as_str());
                    self.statements(&function.body, &mut Scope::new());
                }
                Stmt::Pass(_) => {}
                // An unsupported statement might rebind any tracked name.
                _ => names.clear(),
            }
        }
    }

    fn with_block(&mut self, items: &[WithItem], body: &[Stmt], names: &mut Scope) {
        let mut incoming = names.clone();
        for item in items {
            self.expression(&item.context_expr, names);
            let binding = names::resolve(&item.context_expr, names);
            match binding {
                Some(Binding::Transaction) => {}
                Some(Binding::Cursor) if matches!(item.context_expr, Expr::Call(_)) => {}
                Some(Binding::Connection | Binding::Cursor) => incoming.clear(),
                _ => {
                    names.clear();
                    incoming.clear();
                }
            }
            if let Some(target) = &item.optional_vars {
                names::assign(names, target, binding);
            }
        }
        self.statements(body, names);
        names.retain(|name, proof| incoming.get(name) == Some(proof));
    }
}
