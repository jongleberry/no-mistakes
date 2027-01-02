//! Lowers a top-level helper's AST to a [`Program`].

mod arrays;
mod columns;
mod compound;
mod expr;
mod filters;
mod params;
mod readonly;
mod readonly_expr;
pub(super) mod selection;
mod stmt;
mod switch;
mod template;
pub(crate) use template::membership_receiver;

pub(crate) use switch::names as throwing_names;

use super::{Expr, Mark, Param, Program, Stmt};
use crate::embedded::tags::SqlTagNames;
use no_mistakes_ts_facts::syntax_helpers::byte_offset_to_line;
use oxc_ast::ast::{CallExpression, FormalParameters, FunctionBody, TSType};
use oxc_span::GetSpan;
use std::collections::HashSet;

/// What lowering reads about the declaring file.
pub(crate) struct Ctx<'a> {
    pub(crate) source: &'a str,
    pub(crate) tags: &'a SqlTagNames,
    /// Local names of the `SQLStatement` type.
    pub(crate) builder_types: &'a HashSet<String>,
    /// Names that are not the trusted tag even when spelled like it
    /// (top-level rebindings; the function's own parameters are added here).
    pub(crate) rebound: &'a dyn Fn(&str) -> bool,
    /// Same-file functions whose bodies always throw.
    pub(crate) throws: &'a HashSet<String>,
}

/// The body of a callable: statements, or an arrow function's expression.
pub(crate) enum Body<'a, 'b> {
    Statements(&'b FunctionBody<'a>),
    Expression(&'b oxc_ast::ast::Expression<'a>),
}

/// Lowering state for one function.
pub(super) struct Scope<'c, 'a> {
    pub(super) ctx: &'c Ctx<'a>,
    /// Parameter names, which can shadow the trusted tag.
    pub(super) params: Vec<String>,
    /// Names declared so far in the function (parameters and locals).
    pub(super) declared: Vec<String>,
    /// A nested function declaration was seen; see `Program::body`.
    pub(super) hoisted: bool,
}

impl Scope<'_, '_> {
    pub(super) fn is_declared(&self, name: &str) -> bool {
        self.declared.iter().any(|declared| declared == name)
    }

    pub(super) fn is_rebound(&self, name: &str) -> bool {
        self.is_declared(name) || (self.ctx.rebound)(name)
    }

    pub(super) fn mark(&self, span: oxc_span::Span) -> Mark {
        let origin = span.start;
        Mark {
            line: byte_offset_to_line(self.ctx.source, origin as usize),
            origin,
        }
    }
}

/// One call on its own, as a helper's statement would be lowered.
pub(crate) fn lower_call(call: &CallExpression<'_>, ctx: &Ctx<'_>) -> Stmt {
    let mut scope = Scope {
        ctx,
        params: Vec::new(),
        declared: Vec::new(),
        hoisted: false,
    };
    Stmt::Expr(expr::call_expression(&mut scope, call))
}

/// `None` for a parameter list the model cannot bind (nested or array
/// destructuring, rest, duplicate names). Statements it cannot model lower to `Opaque` instead.
pub(crate) fn lower(
    params: &FormalParameters<'_>,
    body: Body<'_, '_>,
    ctx: &Ctx<'_>,
) -> Option<Program> {
    let mut scope = Scope {
        ctx,
        params: Vec::new(),
        declared: Vec::new(),
        hoisted: false,
    };
    let mut lowered = params::lower(&mut scope, params)?;
    let mut body = match body {
        Body::Statements(body) => {
            let mut stmts = stmt::block(&mut scope, &body.statements)?;
            filters::normalize(&scope, &body.statements, &mut stmts);
            stmts
        }
        Body::Expression(expression) => {
            let mark = scope.mark(expression.span());
            vec![Stmt::Return(
                Some(expr::lower(&mut scope, expression)),
                mark,
            )]
        }
    };
    if scope.hoisted {
        // Runs first, so a hoisted function is never silently skipped.
        body.insert(0, Stmt::Opaque);
    }
    if let Some(index) = append_receiver(&lowered, &body) {
        // Keep untyped helpers (including any and unknown) opaque. A named
        // type alone is insufficient: the call must supply a tracked builder.
        let receiver = &params.items[index];
        lowered[index].builder |= !receiver.optional
            && receiver.type_annotation.as_ref().is_some_and(|annotation| {
                matches!(annotation.type_annotation, TSType::TSTypeReference(_))
            });
    }
    Some(Program {
        top_level: true,
        ..Program::new(lowered, body)
    })
}

impl Program {
    /// Whether any reachable-looking node can contribute SQL text.
    pub(crate) fn contributes_sql(&self) -> bool {
        self.body.iter().any(stmt::contributes_sql)
    }

    /// Whether the helper returns a list joined into text.
    pub(crate) fn returns_join(&self) -> bool {
        !self.params.iter().any(|param| param.builder) && columns::returned(&self.body)
    }
}

/// A tracked builder can also be passed through a structural type. Only
/// accept a discarded append of a bind-only tag. This flag allows binding
/// an actual builder argument; it never turns a scalar into one.
fn append_receiver(params: &[Param], body: &[Stmt]) -> Option<usize> {
    if params
        .iter()
        .any(|param| param.fields.is_some() || param.default.is_some())
    {
        return None;
    }
    let (body, guard) = match body {
        [Stmt::If(Expr::Ident(test), yes, no)] if no.is_empty() => (yes.as_slice(), Some(test)),
        body => (body, None),
    };
    let [Stmt::Expr(Expr::Append(target, argument, _))] = body else {
        return None;
    };
    let (Expr::Ident(receiver), Expr::Sql(_, holes, true)) = (target.as_ref(), argument.as_ref())
    else {
        return None;
    };
    let input = |id: &String| id != receiver && params.iter().any(|p| p.name == *id);
    if !guard.is_none_or(input)
        || !holes
            .iter()
            .all(|(value, _)| matches!(value, Expr::Ident(id) if input(id)))
    {
        return None;
    }
    params
        .iter()
        .position(|p| p.name == *receiver && !p.scalar && !p.array)
}
