//! What a class holds on its static side, which a property read of it can give.

use super::sql_summary::SqlSummary;
use super::sql_text::summarize;
use oxc_ast::ast::{Class, ClassElement, Expression, MethodDefinitionKind};

/// The name a class expression is known by, which its own source cannot spell.
pub(super) fn class_key(class: &Class<'_>) -> String {
    format!("class@{}", class.span.start)
}

pub(super) fn static_side(class: &Class<'_>) -> SqlSummary {
    let mut out = SqlSummary {
        // An ambient value is written where the scan does not look.
        possible: class.declare,
        ..SqlSummary::default()
    };
    for element in &class.body.body {
        match element {
            ClassElement::StaticBlock(_) => out.possible = true,
            ClassElement::PropertyDefinition(property) if property.r#static => {
                out.possible |= property.declare;
                if let Some(value) = &property.value {
                    summarize(value, &mut out);
                }
            }
            ClassElement::AccessorProperty(accessor) if accessor.r#static => {
                if let Some(value) = &accessor.value {
                    summarize(value, &mut out);
                }
            }
            ClassElement::MethodDefinition(method) if method.r#static => {
                out.possible |= method.kind == MethodDefinitionKind::Get;
            }
            _ => {}
        }
    }
    // Statics are inherited.
    match class.heritage_expression() {
        None | Some(Expression::NullLiteral(_)) => {}
        Some(Expression::Identifier(base)) => {
            out.names
                .insert((base.name.to_string(), Some(String::new())));
        }
        Some(_) => out.possible = true,
    }
    out
}
