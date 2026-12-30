//! BullMQ unwraps the module default and then a default property on it.
use super::QueueVisitor;
use crate::extract_job_id::referenced_symbol;
use no_mistakes_ts_facts::ast::property_key_name;
use no_mistakes_ts_facts::fx::FxHashMap;
use oxc_ast::ast::{
    AssignmentExpression, AssignmentTarget, Expression, ObjectPropertyKind, Program, Statement,
};
use oxc_span::GetSpan;
use oxc_syntax::operator::AssignmentOperator;
use std::collections::HashSet;

#[derive(Clone, Debug, Default)]
pub(crate) enum CommonJs {
    #[default]
    Absent,
    Unknown,
    Binding(String),
}

pub(super) fn processor(
    program: &Program<'_>,
    visitor: &mut QueueVisitor<'_>,
    aliases: &mut HashSet<String>,
    names: &mut FxHashMap<u32, String>,
) -> CommonJs {
    let Some(scope) = visitor.scoping else {
        return CommonJs::Absent;
    };
    let globals = scope.root_unresolved_references();
    // A second reference can replace the callable through either spelling,
    // including a conditional write or a computed property.
    let references = ["exports", "module"]
        .iter()
        .filter_map(|key| globals.get(*key))
        .map(|refs| refs.len())
        .sum::<usize>();
    if references == 0 {
        return CommonJs::Absent;
    }
    for stmt in &program.body {
        let Some((assign, root)) = assignment(stmt) else {
            continue;
        };
        if !globals.contains_key(root) {
            continue;
        }
        if references != 1 || program.body.iter().any(is_export) {
            return CommonJs::Unknown;
        }
        let Some(value) = value(assign) else {
            return CommonJs::Unknown;
        };
        // Only the whole module forwards named exports. A default property or
        // an unrelated require does not make this module a queue barrel.
        if matches!(&assign.left, AssignmentTarget::StaticMemberExpression(m) if m.property.name == "exports")
            && globals.contains_key("require")
        {
            if let Some(source) = forwarded_module(assign.right.get_inner_expression()) {
                visitor.facts.star_exports.push(source);
            }
        }
        if value.is_function() {
            names.insert(value.span().start, "default".into());
            return CommonJs::Binding("default".into());
        }
        if let Expression::Identifier(id) = value {
            let Some(symbol) = referenced_symbol(visitor, id) else {
                return CommonJs::Unknown;
            };
            if scope.symbol_is_mutated(symbol) || !scope.symbol_redeclarations(symbol).is_empty() {
                return CommonJs::Unknown;
            }
            // Only a direct module.exports assignment leaves the callable's
            // own default property for BullMQ to unwrap.
            if matches!(&assign.left, AssignmentTarget::StaticMemberExpression(m) if m.property.name == "exports")
                && matches!(
                    assign.right.get_inner_expression(),
                    Expression::Identifier(_)
                )
            {
                visitor.processor_consts.commonjs_callable = Some(symbol);
            }
            aliases.insert(id.name.to_string());
            return CommonJs::Binding(id.name.to_string());
        }
        return CommonJs::Unknown;
    }
    CommonJs::Absent
}

impl QueueVisitor<'_> {
    pub(crate) fn note_callable_default(&mut self, assign: &AssignmentExpression<'_>) {
        let Some(symbol) = self.processor_consts.commonjs_callable else {
            return;
        };
        let Some(member) = assign.left.as_member_expression() else {
            return;
        };
        if member
            .static_property_name()
            .is_some_and(|key| key.as_str() != Some("default"))
        {
            return;
        }
        let same = |expr: &Expression<'_>| matches!(expr.get_inner_expression(), Expression::Identifier(id) if referenced_symbol(self, id) == Some(symbol));
        if same(member.object()) && !same(&assign.right) {
            self.facts.commonjs = CommonJs::Unknown;
        }
    }
}

fn is_export(stmt: &Statement<'_>) -> bool {
    matches!(
        stmt,
        Statement::ExportDefaultDeclaration(_)
            | Statement::ExportNamedDeclaration(_)
            | Statement::ExportDeclaration(_)
            | Statement::ExportAllDeclaration(_)
    )
}

fn assignment<'b, 'a>(
    stmt: &'b Statement<'a>,
) -> Option<(&'b AssignmentExpression<'a>, &'static str)> {
    let Statement::ExpressionStatement(stmt) = stmt else {
        return None;
    };
    let Expression::AssignmentExpression(assign) = stmt.expression.get_inner_expression() else {
        return None;
    };
    let AssignmentTarget::StaticMemberExpression(member) = &assign.left else {
        return None;
    };
    match (
        member.object.get_inner_expression(),
        member.property.name.as_str(),
    ) {
        (Expression::Identifier(id), "exports") if id.name == "module" => Some((assign, "module")),
        (Expression::Identifier(id), "default") if id.name == "exports" => {
            Some((assign, "exports"))
        }
        (Expression::StaticMemberExpression(base), "default")
            if base.property.name == "exports"
                && matches!(&base.object, Expression::Identifier(id) if id.name == "module") =>
        {
            Some((assign, "module"))
        }
        _ => None,
    }
}

fn value<'b, 'a>(assign: &'b AssignmentExpression<'a>) -> Option<&'b Expression<'a>> {
    if assign.operator != AssignmentOperator::Assign {
        return None;
    }
    let value = assign.right.get_inner_expression();
    let Expression::ObjectExpression(obj) = value else {
        return Some(value);
    };
    let [ObjectPropertyKind::ObjectProperty(prop)] = obj.properties.as_slice() else {
        return None;
    };
    (matches!(&assign.left, AssignmentTarget::StaticMemberExpression(m) if m.property.name == "exports")
        && !prop.key.is_computed() && property_key_name(&prop.key).as_deref() == Some("default"))
        .then(|| prop.value.get_inner_expression())
}

fn forwarded_module(value: &Expression<'_>) -> Option<String> {
    let Expression::CallExpression(call) = value else {
        return None;
    };
    if !call.callee.is_specific_id("require") || call.arguments.len() != 1 {
        return None;
    }
    crate::extract_helpers::static_string(call.arguments[0].as_expression()?)
}
