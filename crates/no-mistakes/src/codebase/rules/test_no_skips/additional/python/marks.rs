use super::{AllowKind, BTreeMap, Expr, Reader};

// These values cannot collide with an imported Python path.
pub(super) const UNKNOWN: &str = "<ambiguous mark>";
const ENABLED: &str = "<enabled mark>";
const CONDITIONAL_XFAIL: &str = "<conditional xfail>";

fn recognized(name: &str) -> bool {
    matches!(
        name,
        "pytest.mark.skip"
            | "pytest.mark.skipif"
            | "pytest.mark.xfail"
            | "pytest.mark.parametrize"
            | "unittest.skip"
            | "unittest.skipIf"
            | "unittest.skipUnless"
            | CONDITIONAL_XFAIL
            | UNKNOWN
            | ENABLED
    )
}

pub(super) fn merge(agreed: &mut BTreeMap<String, String>, branch: &BTreeMap<String, String>) {
    for (key, value) in branch {
        if recognized(value) && !agreed.contains_key(key) {
            agreed.insert(key.clone(), UNKNOWN.into());
        }
    }
    agreed.retain(|key, value| {
        if branch.get(key) == Some(value) {
            return true;
        }
        if recognized(value) || branch.get(key).is_some_and(|v| recognized(v)) {
            *value = UNKNOWN.into();
            return true;
        }
        false
    });
}

pub(super) fn is_decorator(name: &str) -> bool {
    recognized(name) && name != UNKNOWN
        || name
            .strip_prefix("pytest.mark.")
            .is_some_and(|mark| !mark.contains('.'))
}

impl Reader<'_> {
    pub(super) fn assign(&mut self, target: &Expr, mark: Option<&str>) {
        self.unbind(target);
        if let (Some(name), Some(mark)) = (target.as_name_expr(), mark) {
            self.imports.insert(name.id.to_string(), mark.into());
        }
    }

    pub(super) fn alias(&self, expr: &Expr) -> Option<String> {
        if let Expr::If(branch) = expr {
            if let Expr::BooleanLiteral(test) = branch.test.as_ref() {
                return self.alias(if test.value {
                    &branch.body
                } else {
                    &branch.orelse
                });
            }
            let left = self.alias(&branch.body);
            let right = self.alias(&branch.orelse);
            return if left == right {
                left
            } else {
                Some(UNKNOWN.into())
            };
        }
        let name = self.name(expr);
        if let Expr::Call(call) = expr {
            if call.func.is_call_expr() {
                return recognized(&name).then(|| UNKNOWN.into());
            }
            if !recognized(&name)
                && call
                    .arguments
                    .args
                    .iter()
                    .any(|arg| recognized(&self.name(arg)))
            {
                return Some(UNKNOWN.into());
            }
        }
        if !recognized(&name) {
            return None;
        }
        let Some(call) = expr.as_call_expr() else {
            return Some(name);
        };
        let condition = call.arguments.find_argument_value("condition", 0);
        if let Some(Expr::BooleanLiteral(flag)) = condition {
            let inactive = match name.as_str() {
                "unittest.skipUnless" => flag.value,
                "pytest.mark.skipif" => {
                    !flag.value
                        && call
                            .arguments
                            .args
                            .iter()
                            .skip(1)
                            .all(|expr| matches!(expr,Expr::BooleanLiteral(b) if !b.value))
                }
                "unittest.skipIf" | "pytest.mark.xfail" => !flag.value,
                _ => false,
            };
            if inactive {
                return Some(ENABLED.into());
            }
        }
        if name == "pytest.mark.xfail" && condition.is_some() {
            return Some(CONDITIONAL_XFAIL.into());
        }
        Some(name)
    }

    pub(super) fn mark(&mut self, expr: &Expr, pytestmark: bool) -> bool {
        if let Expr::List(list) = expr {
            let mut params = false;
            for item in &list.elts {
                params |= self.mark(item, pytestmark);
            }
            return params;
        }
        let name = self.alias(expr).unwrap_or_else(|| self.name(expr));
        self.resolved_mark(self.line(expr), &name, pytestmark)
    }

    pub(super) fn resolved_mark(&mut self, line: usize, name: &str, pytestmark: bool) -> bool {
        let kind = match name {
            "pytest.mark.parametrize" => return true,
            "pytest.mark.skip" | "pytest.mark.xfail" | "unittest.skip" => AllowKind::Skip,
            "pytest.mark.skipif"
            | "unittest.skipIf"
            | "unittest.skipUnless"
            | CONDITIONAL_XFAIL => AllowKind::Conditional,
            ENABLED => return false,
            other if other == UNKNOWN || (pytestmark && !other.starts_with("pytest.mark.")) => {
                self.cases.skip_gaps.insert(
                    line,
                    "Cannot resolve this test mark. Use a direct mark or a single local binding.",
                );
                return false;
            }
            _ => return false,
        };
        self.cases.skip(
            line,
            if self.guarded {
                AllowKind::Conditional
            } else {
                kind
            },
            if name == CONDITIONAL_XFAIL {
                "pytest.mark.xfail"
            } else {
                name
            },
        );
        false
    }
}
