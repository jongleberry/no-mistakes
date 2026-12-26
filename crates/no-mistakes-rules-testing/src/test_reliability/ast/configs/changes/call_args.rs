use super::super::super::Collector;
use super::super::functions::LocalFunction;
use super::super::member_path::{is_transparent_wrapper, MemberPath};
use oxc_ast::ast::{Argument, BindingPattern, CallExpression, NewExpression};
use oxc_ast::AstKind;
use oxc_semantic::{NodeId, SymbolId};
use oxc_span::{GetSpan, Span};

mod readonly;
use readonly::is_escaped_member;

fn call_arg_position(args: &[Argument<'_>], span: Span) -> Option<(usize, bool)> {
    args.iter().enumerate().find_map(|(i, arg)| match arg {
        Argument::SpreadElement(spread) if spread.argument.span() == span => Some((i, true)),
        _ if arg.span() == span => Some((i, false)),
        _ => None,
    })
}

fn push_pattern_symbols(pattern: &BindingPattern<'_>, out: &mut Vec<SymbolId>) {
    out.extend(
        pattern
            .get_binding_identifiers()
            .into_iter()
            .filter_map(|id| id.symbol_id.get()),
    );
}

fn local_param_symbols(
    func: LocalFunction<'_>,
    arg_index: usize,
    is_spread: bool,
    out: &mut Vec<SymbolId>,
) {
    let params = func.params();
    if is_spread {
        params
            .items
            .iter()
            .for_each(|p| push_pattern_symbols(&p.pattern, out));
        if let Some(rest) = &params.rest {
            push_pattern_symbols(&rest.rest.argument, out);
        }
    } else if let Some(param) = params.items.get(arg_index) {
        push_pattern_symbols(&param.pattern, out);
    } else if let Some(rest) = &params.rest {
        push_pattern_symbols(&rest.rest.argument, out);
    }
}

fn local_call_escapes_untracked(
    func: LocalFunction<'_>,
    arg_index: usize,
    is_spread: bool,
) -> bool {
    match func {
        LocalFunction::Function(f) => {
            f.body.is_none()
                || is_spread
                || (arg_index >= f.params.items.len() && f.params.rest.is_none())
        }
        LocalFunction::Arrow(_) => false,
    }
}

impl<'ast> Collector<'_, 'ast> {
    pub(super) fn mutating_call_arg(
        &self,
        call: &'ast CallExpression<'ast>,
        span: Span,
        path: &MemberPath<'ast>,
        is_primitive: bool,
    ) -> bool {
        if self.mutates_first_arg(call, span) {
            return true;
        }
        if is_primitive || !is_escaped_member(path) {
            return false;
        }
        let Some((arg_index, is_spread)) = call_arg_position(&call.arguments, span) else {
            return false;
        };
        if self.is_readonly_call(call, arg_index) {
            return false;
        }
        match self.local_function(&call.callee) {
            Some(func) => local_call_escapes_untracked(func, arg_index, is_spread),
            None => true,
        }
    }

    pub(super) fn mutating_new_arg(
        &self,
        call: &NewExpression<'ast>,
        span: Span,
        path: &MemberPath<'ast>,
        is_primitive: bool,
    ) -> bool {
        !is_primitive
            && is_escaped_member(path)
            && call_arg_position(&call.arguments, span).is_some()
    }

    pub(super) fn push_call_param_aliases(&self, reference: NodeId, out: &mut Vec<SymbolId>) {
        let nodes = self.bindings.semantic.nodes();
        let mut span = nodes.kind(reference).span();
        let mut path = MemberPath::new();
        for parent in nodes.ancestor_kinds(reference) {
            if is_transparent_wrapper(parent) || path.step(parent, span) {
                span = parent.span();
                continue;
            }
            if let AstKind::CallExpression(call) = parent {
                if !is_escaped_member(&path) {
                    return;
                }
                let Some((arg_index, is_spread)) = call_arg_position(&call.arguments, span) else {
                    return;
                };
                if let Some(func) = self.local_function(&call.callee) {
                    local_param_symbols(func, arg_index, is_spread, out);
                }
            }
            return;
        }
    }

    pub(in super::super) fn commonjs_mutating_call_arg(
        &self,
        call: &'ast CallExpression<'ast>,
        span: Span,
        path: &MemberPath<'ast>,
    ) -> bool {
        if self.mutates_first_arg(call, span) {
            return true;
        }
        if !is_escaped_member(path) {
            return false;
        }
        let Some((arg_index, is_spread)) = call_arg_position(&call.arguments, span) else {
            return false;
        };
        if self.is_readonly_call(call, arg_index) {
            return false;
        }
        let Some(func) = self.local_function(&call.callee) else {
            return true;
        };
        if local_call_escapes_untracked(func, arg_index, is_spread) {
            return true;
        }
        let mut syms = Vec::new();
        local_param_symbols(func, arg_index, is_spread, &mut syms);
        syms.into_iter().any(|sym| self.is_symbol_changed(sym))
    }
}
