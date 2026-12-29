use super::super::layers::ObjectBinding;
use super::{Binding, Bindings, Expression, Program, Statement, SuiteOptions};
use oxc_ast::ast::IdentifierReference;
use oxc_semantic::Scoping;

// Skip only proven assignments to the original object. A write to an
// alias or import must still reach the shared mutation analysis.
pub(super) fn apply(program: &Program<'_>, bindings: &mut Bindings, scope: &Scoping) {
    let mut candidates = crate::fx::fx_map::<_, Vec<String>>();
    let written =
        no_mistakes_playwright::playwright_urls::option_writes(program, scope, |statement| {
            let Some((id, base)) = direct(statement) else {
                return false;
            };
            if let Some(symbol) = scope
                .get_root_binding(id.name)
                .filter(|&s| scope.symbol_flags(s).is_import())
            {
                candidates.entry(symbol).or_default().push(base);
                return false;
            }
            let Some(Binding::Object(object)) = bindings.get_mut(id.name.as_str()) else {
                return false;
            };
            object.options = SuiteOptions::Base(base);
            true
        });
    for (symbol, may_replace_page) in written {
        let ident = scope.symbol_ident(symbol);
        if scope.get_root_binding(ident) != Some(symbol) {
            continue;
        }
        if scope.symbol_flags(symbol).is_import() {
            bindings.insert(
                ident.to_string(),
                Binding::Object(ObjectBinding {
                    may_replace_page,
                    options: SuiteOptions::Unreadable(
                        candidates.remove(&symbol).unwrap_or_default(),
                    ),
                    id: None,
                }),
            );
        } else if let Some(Binding::Object(object)) = bindings.get_mut(ident.as_str()) {
            object.may_replace_page = may_replace_page;
            let possible = match &mut object.options {
                SuiteOptions::Base(text) | SuiteOptions::InitialBase(text) => {
                    vec![std::mem::take(text)]
                }
                _ => Vec::new(),
            };
            object.options = SuiteOptions::Unreadable(possible);
        }
    }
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

pub(super) fn initializer(expr: &Expression<'_>) -> SuiteOptions {
    if let Expression::StringLiteral(text) = expr.get_inner_expression() {
        if let Some(value) = text.value.as_str() {
            return SuiteOptions::InitialBase(value.to_owned());
        }
    }
    // The property is known. A later baseURL can overwrite its value,
    // unlike an opaque object mutation that could replace the page.
    SuiteOptions::UnknownBase
}
