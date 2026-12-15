use super::{AstKind, CallExpression, Expression, PathAnchor, PathOrigin, Projector, Statement};
use crate::module_facts::arguments::path_origin::bindings::owned;

impl<'a> Projector<'a, '_> {
    pub(super) fn owned_helper_origin(
        &mut self,
        call: &CallExpression<'a>,
        depth: usize,
    ) -> Option<PathOrigin> {
        let (kind, symbol) = self.getter_kind(call)?;
        let body = match kind {
            AstKind::Function(function)
                if !function.generator && function.params.rest.is_none() =>
            {
                function.body.as_deref()?
            }
            AstKind::VariableDeclarator(declaration) if self.immutable_binding(symbol) => {
                match declaration.init.as_ref()?.get_inner_expression() {
                    Expression::ArrowFunctionExpression(arrow) if arrow.params.rest.is_none() => {
                        arrow.body.as_function_body()?
                    }
                    Expression::FunctionExpression(function)
                        if !function.generator && function.params.rest.is_none() =>
                    {
                        function.body.as_deref()?
                    }
                    _ => return None,
                }
            }
            _ => return None,
        };
        let mut origins = Vec::new();
        if self.owned_statements(&body.statements, depth + 1, &mut origins)? {
            return None;
        }
        let mut result = PathOrigin::alternatives(origins);
        result.remap_factory(body.span, call.span.start);
        Some(result)
    }

    pub(super) fn factory_return(&mut self, expr: &Expression<'a>, depth: usize) -> PathOrigin {
        let Expression::ConditionalExpression(choice) = expr.get_inner_expression() else {
            return self.origin(expr, depth);
        };
        if depth >= 16 || !self.take() {
            return PathOrigin::unknown();
        }
        let left = self.factory_return(&choice.consequent, depth + 1);
        let right = self.factory_return(&choice.alternate, depth + 1);
        if owned(&left) && owned(&right) {
            PathOrigin::alternatives(vec![left, right])
        } else {
            PathOrigin::unknown()
        }
    }

    fn owned_statements(
        &mut self,
        statements: &[Statement<'a>],
        depth: usize,
        origins: &mut Vec<PathOrigin>,
    ) -> Option<bool> {
        let mut falls_through = true;
        for statement in statements {
            falls_through &= self.owned_statement(statement, depth + 1, origins)?;
        }
        Some(falls_through)
    }

    fn owned_statement(
        &mut self,
        statement: &Statement<'a>,
        depth: usize,
        origins: &mut Vec<PathOrigin>,
    ) -> Option<bool> {
        if depth >= 16 || !self.take() {
            return None;
        }
        match statement {
            Statement::ReturnStatement(returned) => {
                let origin = self.factory_return(returned.argument.as_ref()?, depth + 1);
                if !origin.atoms().iter().all(|origin| {
                    origin.anchor == PathAnchor::Temp
                        && origin.root_tails.is_empty()
                        && !origin.dynamic
                        && !origin.segments.iter().any(|part| part == "..")
                }) {
                    return None;
                }
                origins.push(origin);
                Some(false)
            }
            Statement::BlockStatement(block) => {
                self.owned_statements(&block.body, depth + 1, origins)
            }
            Statement::IfStatement(branch) => {
                let consequent = self.owned_statement(&branch.consequent, depth + 1, origins)?;
                let alternate = match &branch.alternate {
                    Some(alternate) => self.owned_statement(alternate, depth + 1, origins)?,
                    None => true,
                };
                Some(consequent || alternate)
            }
            Statement::ForOfStatement(looped) => {
                self.owned_statement(&looped.body, depth + 1, origins)?;
                Some(true)
            }
            Statement::VariableDeclaration(_) | Statement::ExpressionStatement(_) => Some(true),
            _ => None,
        }
    }
}

impl PathOrigin {
    pub(in super::super) fn remap_factory(&mut self, span: oxc_span::Span, invocation: u32) {
        // Captures retain their identity. Keep inner sites for links written
        // inside the helper before its result reaches this call.
        for sites in [
            &mut self.temp_sites,
            &mut self.temp_choice,
            &mut self.suffix_choice.binding,
        ] {
            if sites
                .last()
                .is_some_and(|&id| span.start <= id && id < span.end)
            {
                sites.push(invocation);
            }
        }
        for alternative in &mut self.alternatives {
            alternative.remap_factory(span, invocation);
        }
    }
}

pub(super) fn forget_suffix_choices(origins: &mut [PathOrigin]) {
    // A mutable read can observe a value from a previous iteration.
    for origin in origins {
        origin.suffix_choice.clear();
        for atom in &mut origin.alternatives {
            atom.suffix_choice.clear();
        }
    }
}
