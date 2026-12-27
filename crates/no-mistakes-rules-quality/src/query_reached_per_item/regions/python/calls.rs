use super::super::{LoopCall, Target};
use super::{Expr, Parameters, PythonVisitor, Visitor};
use ruff_python_ast::ExprCall;

impl PythonVisitor {
    fn line_of(&self, offset: usize) -> u32 {
        self.line_starts.partition_point(|&start| start <= offset) as u32
    }

    pub(super) fn record_call(
        &mut self,
        callee: &str,
        line: u32,
        resolved: Option<Target>,
        awaited: bool,
    ) {
        // Building a generator, map or filter iterator does not execute its body.
        let (callee, resolved) = if self.deferred_body {
            ("<callback>", None)
        } else {
            (callee, resolved)
        };
        if let Some(function) = self.fn_stack.last() {
            self.scan.body_calls.push((
                function.clone(),
                resolved.clone().unwrap_or_else(|| Target::named(callee)),
            ));
        }
        if let Some(construct) = self.loop_stack.last() {
            self.scan.loops.push(LoopCall {
                resolved,
                awaited,
                line,
                callee: callee.to_string(),
                construct,
                shadowed: self.temporary_shadows.iter().any(|name| name == callee),
                function: self
                    .fn_stack
                    .last()
                    .cloned()
                    .unwrap_or_else(|| "<module>".to_string()),
            });
        }
    }
    pub(super) fn visit_param_defaults(&mut self, params: &Parameters) {
        for param in params.iter_non_variadic_params() {
            if let Some(default) = &param.default {
                self.visit_expr(default);
            }
        }
    }

    pub(super) fn visit_call(&mut self, call: &ExprCall, awaited: bool) {
        let line = self.line_of(call.range_start.to_usize());
        let callee = name_chain(&call.func).unwrap_or_else(|| {
            if let Expr::Attribute(attr) = &*call.func {
                self.visit_expr(&attr.value);
                format!("<expr>.{}", attr.attr)
            } else {
                self.visit_expr(&call.func);
                "<expr>".to_owned()
            }
        });
        let root = callee.split('.').next().unwrap_or_default();
        let shadowed = self.temporary_shadows.iter().any(|name| name == root)
            || self.module_functions.contains(&callee)
            || self
                .shadow_stack
                .last()
                .unwrap_or(&self.module_bindings)
                .iter()
                .any(|name| name == &callee || name == root || name == "*");
        let lazy = matches!(callee.as_str(), "map" | "filter")
            || (callee == "iter" && call.arguments.args.len() == 2);
        let callback =
            !shadowed && (lazy || matches!(callee.as_str(), "reduce" | "functools.reduce"));
        let list_sort = matches!(&*call.func, Expr::Attribute(attr) if attr.attr.as_str() == "sort"
            && self.receiver(&attr.value) == Some("list"));
        let keyword_callback =
            list_sort || (!shadowed && matches!(callee.as_str(), "sorted" | "min" | "max"));
        if !callback && !keyword_callback {
            self.ordinary_call(call, &callee, line, awaited);
        }
        for (index, argument) in call.arguments.args.iter().enumerate() {
            if matches!(argument, Expr::Generator(_))
                && self.consumes(call, &callee, index, shadowed)
            {
                self.visit_iterable(argument, false);
                continue;
            }
            if callback && index == 0 {
                if !matches!(argument, Expr::NoneLiteral(_)) || callee != "filter" {
                    self.visit_callback(argument, line, lazy);
                }
            } else {
                self.visit_unknown_argument(argument, line);
            }
        }
        for keyword in &call.arguments.keywords {
            let name = keyword.arg.as_ref().map(|name| name.as_str());
            if !shadowed
                && matches!(callee.as_str(), "bytes" | "bytearray")
                && call.arguments.args.is_empty()
                && call.arguments.keywords.len() == 1
                && name == Some("source")
                && matches!(keyword.value, Expr::Generator(_))
            {
                self.visit_iterable(&keyword.value, false);
            } else if keyword_callback && keyword.arg.is_none() {
                self.opaque_callback(line);
                self.visit_expr(&keyword.value);
            } else if keyword_callback && name == Some("key") {
                if !matches!(keyword.value, Expr::NoneLiteral(_)) {
                    self.visit_callback(&keyword.value, line, false);
                }
            } else {
                self.visit_unknown_argument(&keyword.value, line);
            }
        }
    }

    fn visit_callback(&mut self, argument: &Expr, line: u32, lazy: bool) {
        if let Expr::Name(name) = argument {
            let id = name.id.as_str();
            match self.binding_at(name) {
                None if super::builtins::function(id) => return,
                Some(super::known::Binding::Imported(path, _)) if !lazy => {
                    let target = Target::imported(path);
                    self.loop_stack.push("each");
                    self.record_call(id, line, Some(target), false);
                    self.loop_stack.pop();
                    return;
                }
                _ => {}
            }
        }
        if let Expr::Lambda(lambda) = argument {
            self.visit_lambda(lambda, Some(lazy));
        } else {
            self.opaque_callback(line);
            self.visit_expr(argument);
        }
    }

    pub(super) fn visit_lambda(
        &mut self,
        lambda: &ruff_python_ast::ExprLambda,
        callback: Option<bool>,
    ) {
        let previous = self.temporary_shadows.len();
        if let Some(params) = &lambda.parameters {
            self.visit_param_defaults(params);
            self.temporary_shadows
                .extend(params.iter().map(|param| param.name().to_string()));
        }
        self.temporary_shadows
            .extend(super::bindings::target_names(&lambda.body));
        if let Some(lazy) = callback {
            self.loop_stack.push("each");
            let outer = self.deferred_body;
            self.deferred_body |= lazy || super::bindings::yields(&lambda.body);
            self.visit_expr(&lambda.body);
            self.deferred_body = outer;
            self.loop_stack.pop();
        } else {
            let saved_loops = std::mem::take(&mut self.loop_stack);
            let saved_fns = std::mem::take(&mut self.fn_stack);
            self.visit_expr(&lambda.body);
            self.fn_stack = saved_fns;
            self.loop_stack = saved_loops;
        }
        self.temporary_shadows.truncate(previous);
    }

    fn visit_unknown_argument(&mut self, argument: &Expr, line: u32) {
        if matches!(argument, Expr::Lambda(_))
            || name_chain(argument).is_some_and(|name| self.module_functions.contains(&name))
        {
            self.opaque_callback(line);
        }
        self.visit_expr(argument);
    }

    fn opaque_callback(&mut self, line: u32) {
        self.loop_stack.push("each");
        self.record_call("<callback>", line, None, false);
        self.loop_stack.pop();
    }
}

fn name_chain(expr: &Expr) -> Option<String> {
    match expr {
        Expr::Name(name) => Some(name.id.to_string()),
        Expr::Attribute(attr) => Some(format!("{}.{}", name_chain(&attr.value)?, attr.attr)),
        _ => None,
    }
}
