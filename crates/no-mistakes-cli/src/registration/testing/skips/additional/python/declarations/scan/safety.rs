use super::super::flow::Flow;
use super::super::Stmt;
use ruff_text_size::Ranged;

fn simple_parameters(f: &ruff_python_ast::StmtFunctionDef) -> bool {
    let parameters = &f.parameters;
    parameters
        .iter_non_variadic_params()
        .all(|parameter| parameter.default.is_none() && parameter.parameter.annotation.is_none())
        && parameters
            .vararg
            .as_ref()
            .is_none_or(|parameter| parameter.annotation.is_none())
        && parameters
            .kwarg
            .as_ref()
            .is_none_or(|parameter| parameter.annotation.is_none())
}

fn statement_cannot_raise<'a>(stmt: &'a Stmt, flow: &Flow<'a>) -> bool {
    match stmt {
        Stmt::FunctionDef(f) => {
            f.decorator_list.is_empty()
                && f.type_params.is_none()
                && f.returns.is_none()
                && simple_parameters(f)
        }
        Stmt::ClassDef(c) => {
            c.decorator_list.is_empty()
                && c.type_params.is_none()
                && c.arguments.as_ref().is_none_or(|arguments| {
                    arguments.args.is_empty() && arguments.keywords.is_empty()
                })
                && body_cannot_raise(&c.body, &mut Flow::default())
        }
        Stmt::Assign(assign) => {
            assign.value.is_literal_expr()
                && assign.targets.iter().all(|target| target.is_name_expr())
        }
        Stmt::Delete(delete) => delete.targets.iter().all(|target| {
            target
                .as_name_expr()
                .is_some_and(|name| flow.certain_write(&name.id))
        }),
        Stmt::Pass(_) | Stmt::Break(_) | Stmt::Continue(_) => true,
        _ => false,
    }
}

fn record_statement<'a>(stmt: &'a Stmt, flow: &mut Flow<'a>) {
    match stmt {
        Stmt::FunctionDef(f) => flow.write(&f.name, stmt.start()),
        Stmt::ClassDef(c) => flow.write(&c.name, stmt.start()),
        Stmt::Assign(assign) => {
            for target in &assign.targets {
                if let Some(name) = target.as_name_expr() {
                    flow.write(&name.id, stmt.start());
                }
            }
        }
        Stmt::Delete(delete) => {
            for target in &delete.targets {
                if let Some(name) = target.as_name_expr() {
                    flow.delete(&name.id);
                }
            }
        }
        _ => {}
    }
}

pub(super) fn body_cannot_raise<'a>(body: &'a [Stmt], flow: &mut Flow<'a>) -> bool {
    for stmt in body {
        if !statement_cannot_raise(stmt, flow) {
            return false;
        }
        record_statement(stmt, flow);
    }
    true
}
