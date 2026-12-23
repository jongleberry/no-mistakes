//! Playwright's `webServer.command`.

use super::context::SpawnContext;
use super::launch::shell_launch;
use super::literals::{literal_string, string_or_template_literal};
use super::SpawnEdge;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{Expression, ObjectPropertyKind, PropertyKey};

pub(super) fn extract_web_server(
    expr: &Expression,
    ctx: &SpawnContext<'_>,
    out: &mut Vec<SpawnEdge>,
) {
    match unwrap_ts_wrappers(expr) {
        Expression::ArrayExpression(array) => {
            for item in &array.elements {
                if let Some(item) = item.as_expression() {
                    extract_web_server_entry(item, ctx, out);
                }
            }
        }
        expr => extract_web_server_entry(expr, ctx, out),
    }
}

fn extract_web_server_entry(expr: &Expression, ctx: &SpawnContext<'_>, out: &mut Vec<SpawnEdge>) {
    let Expression::ObjectExpression(object) = unwrap_ts_wrappers(expr) else {
        return;
    };
    let mut command: Option<String> = None;
    let mut cwd: Option<String> = None;
    for property in &object.properties {
        let ObjectPropertyKind::ObjectProperty(property) = property else {
            continue;
        };
        let PropertyKey::StaticIdentifier(key) = &property.key else {
            continue;
        };
        match key.name.as_str() {
            "command" => command = string_or_template_literal(&property.value),
            // cwd may be a dynamic join(): only a literal string is read.
            "cwd" => cwd = literal_string(&property.value),
            _ => {}
        }
    }
    if let Some(command) = command {
        let launch = shell_launch(command.split_whitespace(), &|token| {
            ctx.resolve(token, cwd.as_deref()).is_some()
        });
        ctx.push(launch, cwd.as_deref(), None, out);
    }
}
