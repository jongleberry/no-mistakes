//! BullMQ unwraps the module default and then a default property on it.
use no_mistakes_ts_facts::ast::property_key_name;
use no_mistakes_ts_facts::fx::FxHashMap;
use oxc_ast::ast::{
    AssignmentExpression, AssignmentTarget, Expression, ObjectPropertyKind, Program, Statement,
};
use oxc_semantic::Scoping;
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
    scope: Option<&Scoping>,
    aliases: &mut HashSet<String>,
    names: &mut FxHashMap<u32, String>,
) -> CommonJs {
    let Some(scope) = scope else {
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
        if value.is_function() {
            names.insert(value.span().start, "default".into());
            return CommonJs::Binding("default".into());
        }
        if let Expression::Identifier(id) = value {
            if id
                .reference_id
                .get()
                .and_then(|r| scope.get_reference(r).symbol_id())
                .is_some_and(|s| {
                    !scope.symbol_is_mutated(s) && scope.symbol_redeclarations(s).is_empty()
                })
            {
                aliases.insert(id.name.to_string());
                return CommonJs::Binding(id.name.to_string());
            }
        }
        return CommonJs::Unknown;
    }
    CommonJs::Absent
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
