use super::{Expr, Reader, Visitor};
use ruff_python_ast::{visitor::walk_expr, BoolOp};

impl Reader<'_> {
    // Inspect callees rather than the surrounding statement. A call can be
    // evaluated as a return value, a condition or an argument to another call.
    pub(super) fn executed(&mut self, expr: &Expr) {
        let saved = self.guarded;
        match expr {
            Expr::Call(call) => {
                // Do not resolve the result of a factory as its own callee.
                if call.func.is_name_expr()
                    || matches!(call.func.as_ref(), Expr::Attribute(attr) if attr.value.is_name_expr())
                {
                    let name = self.name(&call.func);
                    match name.as_str() {
                        "pytest.importorskip" => {
                            self.cases
                                .skip(self.line(expr), super::AllowKind::Conditional, &name);
                        }
                        "pytest.skip" => self.record(self.line(expr), &name),
                        "pytest.xfail" if self.in_function => self.record(self.line(expr), &name),
                        "self.skipTest" if self.unittest => self.record(self.line(expr), &name),
                        _ => {}
                    }
                }
                walk_expr(self, expr);
            }
            Expr::BoolOp(op) => {
                for value in &op.values {
                    self.visit_expr(value);
                    if let Expr::BooleanLiteral(literal) = value {
                        if literal.value == matches!(op.op, BoolOp::Or) {
                            break;
                        }
                    } else {
                        self.guarded = true;
                    }
                }
            }
            Expr::If(branch) => {
                self.visit_expr(&branch.test);
                if let Expr::BooleanLiteral(literal) = branch.test.as_ref() {
                    self.visit_expr(if literal.value {
                        &branch.body
                    } else {
                        &branch.orelse
                    });
                } else {
                    self.guarded = true;
                    self.visit_expr(&branch.body);
                    self.visit_expr(&branch.orelse);
                }
            }
            Expr::Compare(comparison) => {
                self.visit_expr(comparison.first_operand());
                for value in comparison.comparators() {
                    self.visit_expr(value);
                    self.guarded = true;
                }
            }
            Expr::Lambda(lambda) => {
                if let Some(parameters) = &lambda.parameters {
                    self.visit_parameters(parameters);
                }
            }
            Expr::Generator(generator) => {
                // Only the outer iterable is evaluated at creation time.
                if let Some(first) = generator.generators.first() {
                    self.visit_expr(&first.iter);
                }
            }
            Expr::ListComp(_) | Expr::SetComp(_) | Expr::DictComp(_) => {
                let imports = self.imports.clone();
                walk_expr(self, expr);
                self.imports = imports;
            }
            Expr::Named(named) => {
                self.visit_expr(&named.value);
                self.unbind(&named.target);
            }
            _ => walk_expr(self, expr),
        }
        self.guarded = saved;
    }
}
