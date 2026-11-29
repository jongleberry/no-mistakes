use super::super::{EmbeddedSqlCall, EmbeddedSqlOptions};
use ruff_python_ast::{Arguments, Decorator, Expr, Stmt, WithItem};
use ruff_python_parser::{parse_module, ParseError};
use std::path::Path;

mod calls;
mod compounds;
mod expressions;
mod names;
use names::{Binding, Scope};

pub(super) fn supports(path: &Path, profile: &EmbeddedSqlOptions) -> bool {
    path.extension().is_some_and(|extension| extension == "py")
        && profile.import_specifier == "psycopg"
        && profile.executor_names.iter().any(|name| name == "execute")
}

pub(super) fn extract(source: &str) -> Result<Vec<EmbeddedSqlCall>, ParseError> {
    let module = parse_module(source)?;
    let mut collector = Collector {
        source,
        calls: Vec::new(),
    };
    collector.statements(module.suite(), &mut Scope::new());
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
                    import.level == 0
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
                Stmt::With(statement) if !statement.is_async => {
                    self.with_block(&statement.items, &statement.body, names);
                }
                Stmt::ClassDef(class) => {
                    self.decorators(&class.decorator_list, names);
                    if let Some(arguments) = class.arguments.as_deref() {
                        self.arguments(arguments, names);
                    }
                    names.remove(class.name.as_str());
                    self.statements(&class.body, &mut Scope::new());
                }
                Stmt::FunctionDef(function) => {
                    self.decorators(&function.decorator_list, names);
                    for default in function
                        .parameters
                        .iter_non_variadic_params()
                        .filter_map(|param| param.default())
                    {
                        self.expression(default, names);
                    }
                    names.remove(function.name.as_str());
                    self.statements(&function.body, &mut Scope::new());
                }
                Stmt::If(_)
                | Stmt::Try(_)
                | Stmt::With(_)
                | Stmt::For(_)
                | Stmt::While(_)
                | Stmt::Match(_) => {
                    compounds::visit(self, statement);
                    names.clear();
                }
                Stmt::Pass(_) => {}
                // An unsupported statement might rebind any tracked name.
                _ => names.clear(),
            }
        }
    }

    fn decorators(&mut self, decorators: &[Decorator], names: &mut Scope) {
        for decorator in decorators {
            self.expression(&decorator.expression, names);
        }
    }

    fn arguments(&mut self, arguments: &Arguments, names: &mut Scope) {
        for argument in arguments.iter_source_order() {
            self.expression(argument.value(), names);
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
