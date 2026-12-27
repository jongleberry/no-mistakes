use super::returns::{analyze_returns, ReturnOutcome};
use super::targets::Target;
use super::{Expression, Writes};
use oxc_ast::ast::{Argument, CallExpression};
use oxc_syntax::operator::LogicalOperator;

impl Writes<'_, '_> {
    pub(super) fn member_key(&self, member: &oxc_ast::ast::MemberExpression<'_>) -> Option<String> {
        if self.next_mount.is_some() {
            if let oxc_ast::ast::MemberExpression::ComputedMemberExpression(index) = member {
                if let Expression::NumericLiteral(value) = index.expression.get_inner_expression() {
                    return Some(value.value.to_string());
                }
            }
        }
        member
            .static_property_name()
            .and_then(|key| key.as_str())
            .map(str::to_owned)
    }

    pub(super) fn roots(&self, expression: &Expression<'_>) -> Vec<Target> {
        let mut value = expression.get_inner_expression();
        let mut suffix = Vec::new();
        while let Some(member) = value.get_member_expr() {
            suffix.push(self.member_key(member));
            value = member.object().get_inner_expression();
        }
        suffix.reverse();
        let base = match value {
            Expression::Identifier(id) => self
                .symbol(id)
                .map(|symbol| vec![Target::direct(symbol, Vec::new())])
                .unwrap_or_default(),
            Expression::CallExpression(call) => self.call_roots(call, &suffix),
            Expression::ConditionalExpression(cond) => {
                let mut out = self.roots(&cond.consequent);
                out.extend(self.roots(&cond.alternate));
                out
            }
            Expression::LogicalExpression(logical) => match logical.operator {
                LogicalOperator::And => self.roots(&logical.right),
                LogicalOperator::Or | LogicalOperator::Coalesce => {
                    let mut out = self.roots(&logical.left);
                    out.extend(self.roots(&logical.right));
                    out
                }
            },
            Expression::SequenceExpression(seq) => seq
                .expressions
                .last()
                .map(|last| self.roots(last))
                .unwrap_or_default(),
            Expression::AwaitExpression(awaited) => self.roots(&awaited.argument),
            Expression::ObjectExpression(obj) if self.confined_span.is_some() => {
                self.object_roots(obj)
            }
            Expression::ArrayExpression(arr) if self.confined_span.is_some() => {
                self.array_roots(arr)
            }
            _ => Vec::new(),
        };
        if suffix.is_empty() {
            return base;
        }
        base.into_iter()
            .filter_map(|mut target| {
                for seg in &suffix {
                    target = target.step(seg.clone())?;
                }
                Some(target)
            })
            .collect()
    }

    fn passthrough_call(&self, call: &CallExpression<'_>) -> Vec<Target> {
        let callee = call.callee.get_inner_expression();
        if self.config_wrapper(callee) {
            return call
                .arguments
                .first()
                .and_then(Argument::as_expression)
                .map(|arg| self.roots(arg))
                .unwrap_or_default();
        }
        let mut has_spread = false;
        let arg_targets: Vec<Vec<Target>> = call
            .arguments
            .iter()
            .map(|arg| match arg {
                Argument::SpreadElement(spread) => {
                    has_spread = true;
                    self.roots(&spread.argument)
                }
                other => other
                    .as_expression()
                    .map(|expr| self.roots(expr))
                    .unwrap_or_default(),
            })
            .collect();
        if arg_targets.iter().all(Vec::is_empty) {
            return Vec::new();
        }
        let outcome = match self.func_ref(callee) {
            Some(func) => Some(analyze_returns(self, func)),
            None => self.imported_returns(callee),
        };
        match outcome {
            Some(ReturnOutcome::Aliases(aliases)) if !has_spread => aliases
                .iter()
                .flat_map(|alias| {
                    arg_targets
                        .get(alias.param)
                        .into_iter()
                        .flatten()
                        .filter_map(|target| target.clone().compose(alias))
                })
                .collect(),
            Some(_) => arg_targets.into_iter().flatten().collect(),
            None => Vec::new(),
        }
    }

    fn call_roots(&self, call: &CallExpression<'_>, suffix: &[Option<String>]) -> Vec<Target> {
        let passthrough = self.passthrough_call(call);
        if !passthrough.is_empty() {
            return passthrough;
        }
        let Some(member) = call.callee.get_member_expr() else {
            return Vec::new();
        };
        let Some(method) = member.static_property_name().and_then(|k| k.as_str()) else {
            return Vec::new();
        };
        if matches!(method, "values" | "entries")
            && matches!(member.object().get_inner_expression(), Expression::Identifier(id)
                if id.name == "Object" && self.symbol(id).is_none())
        {
            return self.object_values_roots(call);
        }
        if !matches!(
            method,
            "at" | "find"
                | "slice"
                | "filter"
                | "concat"
                | "flat"
                | "toSorted"
                | "toReversed"
                | "toSpliced"
                | "with"
        ) {
            return Vec::new();
        }
        if matches!(
            suffix.last().and_then(Option::as_deref),
            Some("name" | "testDir" | "length")
        ) {
            return Vec::new();
        }
        self.roots(member.object())
            .into_iter()
            .filter_map(|target| target.step(None))
            .collect()
    }
}
