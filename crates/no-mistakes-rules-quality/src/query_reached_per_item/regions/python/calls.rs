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
        // Constructing a map or filter iterator does not invoke its callback.
        let (callee, resolved) = if self.lazy_callback {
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
        let callback = matches!(
            callee.as_str(),
            "map" | "filter" | "reduce" | "functools.reduce"
        )
        .then_some(0)
        .filter(|_| !shadowed);
        let list_sort = matches!(&*call.func, Expr::Attribute(attr) if attr.attr.as_str() == "sort"
            && self.receiver(&attr.value) == Some("list"));
        let keyword_callback =
            list_sort || (!shadowed && matches!(callee.as_str(), "sorted" | "min" | "max"));
        if callback.is_none() && !keyword_callback {
            self.ordinary_call(call, &callee, line, awaited);
        }
        for (index, argument) in call.arguments.args.iter().enumerate() {
            if callback == Some(index) {
                if !matches!(argument, Expr::NoneLiteral(_)) || callee != "filter" {
                    self.visit_callback(
                        argument,
                        line,
                        matches!(callee.as_str(), "map" | "filter"),
                    );
                }
            } else {
                self.visit_unknown_argument(argument, line);
            }
        }
        for keyword in &call.arguments.keywords {
            if keyword_callback
                && keyword
                    .arg
                    .as_ref()
                    .is_some_and(|name| name.as_str() == "key")
            {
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
            match self.binding(id) {
                None if super::builtins::function(id) => return,
                Some(super::known::Binding::Imported(path)) if !lazy => {
                    let target = Target::named(path);
                    self.loop_stack.push("each");
                    self.record_call(id, line, Some(target), false);
                    self.loop_stack.pop();
                    return;
                }
                _ => {}
            }
        }
        if let Expr::Lambda(lambda) = argument {
            if let Some(params) = &lambda.parameters {
                self.visit_param_defaults(params);
            }
            let previous = self.temporary_shadows.len();
            if let Some(params) = &lambda.parameters {
                self.temporary_shadows
                    .extend(params.iter().map(|param| param.name().to_string()));
            }
            self.loop_stack.push("each");
            let outer = self.lazy_callback;
            self.lazy_callback |= lazy;
            self.visit_expr(&lambda.body);
            self.lazy_callback = outer;
            self.loop_stack.pop();
            self.temporary_shadows.truncate(previous);
        } else {
            self.opaque_callback(line);
            self.visit_expr(argument);
        }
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
