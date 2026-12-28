use super::{
    overrides_project_page, Binding, Bindings, Expression, Program, Statement, SuiteOptions,
};
use no_mistakes_ts_facts::fx::{fx_map, fx_set, FxHashMap};
use oxc_ast::ast::IdentifierReference;
use oxc_ast::ast::{
    BindingPattern, CallExpression, MemberExpression, SimpleAssignmentTarget, UnaryExpression,
    VariableDeclarator,
};
use oxc_ast_visit::{walk, Visit};
use oxc_semantic::{Scoping, SymbolId};

// An importer observes the object after module evaluation. Only a direct,
// unconditional assignment to the original binding can establish a base.
pub(super) fn apply(program: &Program<'_>, bindings: &mut Bindings, scope: &Scoping) {
    if !bindings.values().any(|b| matches!(b, Binding::Object(_))) {
        return;
    }
    let mut writes = Writes {
        scope,
        aliases: fx_map(),
        changes: Vec::new(),
    };
    for statement in &program.body {
        if let Some((name, base)) = direct(statement) {
            writes.record(name, Some(base));
            continue;
        }
        writes.visit_statement(statement);
    }
    writes.finish(bindings);
}

fn direct<'a>(statement: &'a Statement<'a>) -> Option<(&'a IdentifierReference<'a>, String)> {
    let Statement::ExpressionStatement(stmt) = statement else {
        return None;
    };
    let Expression::AssignmentExpression(expr) = stmt.expression.get_inner_expression() else {
        return None;
    };
    let member = expr.left.as_member_expression()?;
    if !expr.operator.is_assign() || member.static_property_name()?.as_str()? != "baseURL" {
        return None;
    }
    let Expression::Identifier(id) = member.object().get_inner_expression() else {
        return None;
    };
    let Expression::StringLiteral(text) = expr.right.get_inner_expression() else {
        return None;
    };
    Some((id, text.value.as_str()?.to_owned()))
}

struct Writes<'s> {
    scope: &'s Scoping,
    aliases: FxHashMap<SymbolId, Vec<SymbolId>>,
    changes: Vec<(SymbolId, Option<String>)>,
}

impl Writes<'_> {
    fn symbol(&self, id: &IdentifierReference<'_>) -> Option<SymbolId> {
        self.scope.get_reference(id.reference_id.get()?).symbol_id()
    }

    fn record(&mut self, id: &IdentifierReference<'_>, base: Option<String>) {
        if let Some(symbol) = self.symbol(id) {
            self.changes.push((symbol, base));
        }
    }

    fn alias(&mut self, name: Option<SymbolId>, value: &Expression<'_>) {
        if let (Some(name), Expression::Identifier(id)) = (name, value.get_inner_expression()) {
            if let Some(source) = self.symbol(id) {
                self.aliases.entry(name).or_default().push(source);
            }
        }
    }

    fn member(&mut self, member: &MemberExpression<'_>) {
        let name = member.static_property_name().and_then(|key| key.as_str());
        if name.is_some_and(|key| !overrides_project_page(key)) {
            return;
        }
        let Expression::Identifier(id) = member.object().get_inner_expression() else {
            return;
        };
        self.record(id, None);
    }

    fn finish(self, bindings: &mut Bindings) {
        let mut tainted = fx_set();
        for (name, base) in self.changes {
            let mut pending = vec![&name];
            let mut seen = fx_set();
            while let Some(target) = pending.pop() {
                if !seen.insert(target) {
                    continue;
                }
                if let Some(sources) = self.aliases.get(target) {
                    pending.extend(sources);
                }
                let ident = self.scope.symbol_ident(*target);
                if self.scope.get_root_binding(ident) != Some(*target) {
                    continue;
                }
                let Some(Binding::Object(options)) = bindings.get_mut(ident.as_str()) else {
                    continue;
                };
                if target == &name && !tainted.contains(target) {
                    if let Some(base) = &base {
                        *options = SuiteOptions::Base(base.clone());
                        continue;
                    }
                }
                tainted.insert(*target);
                // A possible base remains useful for planning, never for coverage.
                let possible = match options {
                    SuiteOptions::Base(text) | SuiteOptions::InitialBase(text) => {
                        Some(std::mem::take(text))
                    }
                    SuiteOptions::Unreadable(base) => base.take(),
                    _ => None,
                };
                *options = SuiteOptions::Unreadable(possible);
            }
        }
    }
}

impl<'a> Visit<'a> for Writes<'_> {
    fn visit_variable_declarator(&mut self, var: &VariableDeclarator<'a>) {
        if let (BindingPattern::BindingIdentifier(id), Some(value)) = (&var.id, &var.init) {
            self.alias(id.symbol_id.get(), value);
        }
        walk::walk_variable_declarator(self, var);
    }

    fn visit_assignment_expression(&mut self, expr: &oxc_ast::ast::AssignmentExpression<'a>) {
        if let oxc_ast::ast::AssignmentTarget::AssignmentTargetIdentifier(id) = &expr.left {
            self.alias(self.symbol(id), &expr.right);
        }
        walk::walk_assignment_expression(self, expr);
    }

    fn visit_simple_assignment_target(&mut self, target: &SimpleAssignmentTarget<'a>) {
        if let Some(member) = target.as_member_expression().or_else(|| {
            target
                .get_expression()?
                .get_inner_expression()
                .as_member_expression()
        }) {
            self.member(member);
        }
        walk::walk_simple_assignment_target(self, target);
    }

    fn visit_unary_expression(&mut self, expr: &UnaryExpression<'a>) {
        if expr.operator.is_delete() {
            if let Some(member) = expr.argument.get_inner_expression().as_member_expression() {
                self.member(member);
            }
        }
        walk::walk_unary_expression(self, expr);
    }

    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        if let Some(target) = super::assign::assigned_object(call) {
            self.record(target, None);
        }
        walk::walk_call_expression(self, call);
    }
}

pub(super) fn initializer(expr: &Expression<'_>) -> SuiteOptions {
    if let Expression::StringLiteral(text) = expr.get_inner_expression() {
        if let Some(value) = text.value.as_str() {
            return SuiteOptions::InitialBase(value.to_owned());
        }
    }
    SuiteOptions::Unreadable(None)
}
