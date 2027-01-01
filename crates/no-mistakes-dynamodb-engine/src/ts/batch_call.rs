use super::control_flow::name;
use super::literals::{prop_key_name, unwrap_ast};
use crate::flow_index::{Binding, FlowIndex};
use oxc_ast::ast::{
    AssignmentExpression, AssignmentTarget, CallExpression, Expression, ObjectPropertyKind,
};

impl FlowIndex {
    pub(super) fn record_chunk_binding(&mut self, left: &oxc_ast::ast::ForStatementLeft<'_>) {
        let oxc_ast::ast::ForStatementLeft::VariableDeclaration(decl) = left else {
            return;
        };
        let [declarator] = decl.declarations.as_slice() else {
            return;
        };
        let oxc_ast::ast::BindingPattern::BindingIdentifier(chunk) = &declarator.id else {
            return;
        };
        let request = self.request(chunk.name.as_str());
        if let Some(paths) = self.batch_paths() {
            paths.chunk = Some(request);
        }
    }

    pub(super) fn index_batch_call(&mut self, call: &CallExpression<'_>) {
        if let Some(Expression::Identifier(id)) =
            call.arguments.first().and_then(|arg| arg.as_expression())
        {
            if let Some(cursor) = self
                .response(id.name.as_str())
                .and_then(|response| response.cursor.clone())
            {
                self.calls
                    .entry(call.span.start as usize)
                    .or_default()
                    .cursor = Some(cursor);
            }
        }
        if let Some(input) = super::control_flow::command_input(call) {
            for prop in &input.properties {
                let ObjectPropertyKind::ObjectProperty(prop) = prop else {
                    continue;
                };
                let key = call.span.start as usize;
                match prop_key_name(&prop.key).as_deref() {
                    Some("RequestItems") => {
                        let request = name(&prop.value).map(|id| self.request(&id));
                        if let Some(paths) = self.batch_paths() {
                            paths.send(key);
                        }
                        let chunk_request = self.is_current_chunk(&prop.value);
                        let response = self.calls.entry(key).or_default();
                        response.chunk_request = chunk_request;
                        response.requests = vec![request];
                        response.fixed_request =
                            matches!(unwrap_ast(&prop.value), Expression::ObjectExpression(_));
                    }
                    Some("ExclusiveStartKey") => {
                        let cursor = name(&prop.value).map(|id| self.request(&id));
                        self.calls.entry(key).or_default().cursor = cursor;
                    }
                    _ => {}
                }
            }
        }
    }

    fn is_current_chunk(&self, expression: &Expression<'_>) -> bool {
        let Expression::ObjectExpression(object) = unwrap_ast(expression) else {
            return false;
        };
        let [ObjectPropertyKind::ObjectProperty(property)] = object.properties.as_slice() else {
            return false;
        };
        let chunk = self
            .current
            .and_then(|key| self.loops.get(&key))
            .and_then(|scope| scope.batch_paths.chunk.as_ref());
        name(&property.value).is_some_and(|id| chunk == Some(&self.request(&id)))
    }
}

impl FlowIndex {
    pub(super) fn assign_response(&mut self, expr: &AssignmentExpression<'_>) {
        let AssignmentTarget::AssignmentTargetIdentifier(target) = &expr.left else {
            let object = match &expr.left {
                AssignmentTarget::StaticMemberExpression(member) => &member.object,
                AssignmentTarget::ComputedMemberExpression(member) => &member.object,
                pattern => return self.write_pattern(pattern),
            };
            if let Some(id) = name(object) {
                match member_copy(expr) {
                    Some(Copy::Identity | Copy::Table) => {}
                    copy => self.record_member_write(&id, matches!(copy, Some(Copy::Attribute))),
                }
            }
            self.record_carried_member_assign(expr);
            return;
        };
        // A possible token advance can paginate. A batch
        // replacement must run on every retry, including short circuits.
        if !expr.operator.is_assign() {
            let id = target.name.as_str();
            let token = [self.value(&expr.right), self.binding(id)]
                .into_iter()
                .flatten()
                .find(|v| expr.operator.is_logical() && matches!(v, Binding::Token(_)));
            self.record_assignment(id, token, None);
            self.bind_value(id.to_owned(), token);
            self.record_carried_assign(expr, None);
            return;
        }
        let alias = name(&expr.right);
        let value = self.value(&expr.right).or_else(|| {
            matches!(unwrap_ast(&expr.right), Expression::ObjectExpression(_))
                .then_some(Binding::Written)
        });
        let receiver = match unwrap_ast(&expr.right) {
            Expression::StaticMemberExpression(member) => name(&member.object),
            _ => None,
        };
        if let (Some(Binding::Subset(call, field)), Some(source)) = (value, receiver) {
            self.record_subset_read(target.name.as_str(), &source, call, field);
        } else {
            self.record_assignment(target.name.as_str(), value, alias.as_deref());
        }
        self.widen_nested_response_assignment(target.name.as_str(), value);
        self.bind_outer_switch_assignment(target.name.as_str(), value);
        self.record_carried_assign(expr, value);
        // Overlay writes in conditional scopes so they cannot replace the binding on other paths.
        self.bind_value(target.name.to_string(), value);
    }
}

enum Copy {
    Identity,
    Table,
    Attribute,
}

// A spread must be the only element, and read the exact same static key.
fn member_copy(expr: &AssignmentExpression<'_>) -> Option<Copy> {
    use oxc_ast::ast::ArrayExpressionElement;
    if !expr.operator.is_assign() {
        return None;
    }
    let (object, key) = match &expr.left {
        AssignmentTarget::StaticMemberExpression(m) => (&m.object, m.property.name.to_string()),
        AssignmentTarget::ComputedMemberExpression(m) => (&m.object, static_key(&m.expression)?),
        _ => return None,
    };
    let id = name(object)?;
    let (value, kind) = match unwrap_ast(&expr.right) {
        Expression::ArrayExpression(array) => {
            let [ArrayExpressionElement::SpreadElement(spread)] = array.elements.as_slice() else {
                return None;
            };
            (unwrap_ast(&spread.argument), Copy::Table)
        }
        Expression::ObjectExpression(object) => {
            let [ObjectPropertyKind::SpreadProperty(spread)] = object.properties.as_slice() else {
                return None;
            };
            (unwrap_ast(&spread.argument), Copy::Attribute)
        }
        value => (value, Copy::Identity),
    };
    let same = match value {
        Expression::StaticMemberExpression(m) => {
            name(&m.object)? == id && m.property.name == key.as_str()
        }
        Expression::ComputedMemberExpression(m) => {
            name(&m.object)? == id && static_key(&m.expression)? == key
        }
        _ => false,
    };
    same.then_some(kind)
}

fn static_key(expr: &Expression<'_>) -> Option<String> {
    use no_mistakes_ts_facts::ast::template_quasi_text;
    match unwrap_ast(expr) {
        Expression::TemplateLiteral(template) if template.quasis.len() == 1 => {
            let quasi = &template.quasis[0];
            quasi.value.cooked?;
            Some(template_quasi_text(quasi).into_owned())
        }
        _ => super::member_mut::computed_prop_name(expr),
    }
}
