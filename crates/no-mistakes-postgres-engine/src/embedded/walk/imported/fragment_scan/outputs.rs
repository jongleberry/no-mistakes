//! A computed primitive survives intervening calls. An object does not:
//! prove only the selected property of a fresh return literal.
use super::{ReturnKind, ScopeVisitor};
use crate::embedded::tags::fragments::Read;
use crate::fx::FxHashMap;
use no_mistakes_ts_facts::ast::property_key_name;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{
    BindingPattern, Expression, FunctionBody, ObjectPropertyKind, Statement,
    VariableDeclarationKind,
};

pub(super) fn classify(visitor: &ScopeVisitor<'_>, body: &FunctionBody<'_>) -> ReturnKind {
    let Some((Statement::ReturnStatement(ret), prefix)) = body.statements.split_last() else {
        return ReturnKind::Unknown;
    };
    let Some(expr @ (Expression::Identifier(_) | Expression::ObjectExpression(_))) =
        ret.argument.as_ref().map(unwrap_ts_wrappers)
    else {
        return ReturnKind::Unknown;
    };
    let tags = visitor.functions.imported_sql_tags();
    let mut generators = FxHashMap::default();
    for statement in prefix {
        match statement {
            Statement::VariableDeclaration(vars) if vars.kind == VariableDeclarationKind::Const => {
                for var in &vars.declarations {
                    let (BindingPattern::BindingIdentifier(id), Some(value)) = (&var.id, &var.init)
                    else {
                        continue;
                    };
                    let Expression::CallExpression(call) = unwrap_ts_wrappers(value) else {
                        continue;
                    };
                    if let Expression::Identifier(name) = unwrap_ts_wrappers(&call.callee) {
                        if tags.is_imported_hole(&call.callee) {
                            generators.insert(id.name.as_str(), name.name.as_str());
                        }
                    }
                }
            }
            Statement::ExpressionStatement(_) => {}
            _ => return ReturnKind::Unknown,
        }
    }
    match expr {
        Expression::Identifier(id) => generators
            .get(id.name.as_str())
            .map_or(ReturnKind::Unknown, |name| {
                ReturnKind::Generated(name.to_string())
            }),
        Expression::ObjectExpression(object) => {
            let mut fields = FxHashMap::default();
            for property in &object.properties {
                let ObjectPropertyKind::ObjectProperty(field) = property else {
                    return ReturnKind::Unknown;
                };
                let Some(key) = property_key_name(&field.key) else {
                    return ReturnKind::Unknown;
                };
                if field.key.is_computed() || key == "__proto__" {
                    return ReturnKind::Unknown;
                }
                fields.remove(key.as_ref());
                let Some(read) = Read::of(&field.value) else {
                    continue;
                };
                if tags.query_data(&read, &visitor.query_results) == Some(true) {
                    fields.insert(key.to_string(), None);
                } else if !read.called && read.path.is_empty() {
                    if let Some(name) = generators.get(read.root.name.as_str()) {
                        fields.insert(key.to_string(), Some(name.to_string()));
                    }
                }
            }
            ReturnKind::Fields(fields)
        }
        _ => ReturnKind::Unknown,
    }
}
