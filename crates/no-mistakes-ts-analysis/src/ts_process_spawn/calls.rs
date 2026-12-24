//! Launches written as calls.

use super::context::SpawnContext;
use super::launch::{argv_launch, shell_launch, Element, Launch, Unreadable};
use super::literals::{callee_name, string_or_template_arg, string_or_template_literal};
use super::SpawnEdge;
use no_mistakes_ts_facts::syntax_helpers::{extract_cwd_from_opts, unwrap_ts_wrappers};
use oxc_ast::ast::{
    Argument, ArrayExpression, ArrayExpressionElement, CallExpression, Expression,
    ObjectPropertyKind, PropertyKey,
};

pub(super) fn named_call(
    call: &CallExpression<'_>,
    ctx: &SpawnContext<'_>,
    out: &mut Vec<SpawnEdge>,
) {
    let Some(name) = callee_name(&call.callee) else {
        return;
    };
    let args = &call.arguments;
    // Without an argument array, the options move up to argument 1.
    let options = args.get(1).and_then(Argument::as_expression);
    let opts_index = match options.map(unwrap_ts_wrappers) {
        Some(Expression::ObjectExpression(_)) => 1,
        _ => 2,
    };
    let is_file = |token: &str, cwd: Option<&str>| ctx.resolve(token, cwd).is_some();
    let (launch, cwd) = match name {
        "exec" | "execSync" => {
            let Some(command) = string_or_template_arg(args, 0) else {
                return;
            };
            let cwd = extract_cwd_from_opts(args, 1);
            let launch = shell_launch(command.split_whitespace(), &|token| {
                is_file(token, cwd.as_deref())
            });
            (launch, cwd)
        }
        "fork" => {
            let launch = Launch {
                script: string_or_template_arg(args, 0),
                loaded: Vec::new(),
            };
            (launch, extract_cwd_from_opts(args, opts_index))
        }
        "spawn" | "spawnSync" | "execFile" | "execFileSync" => {
            let Some(command) = args.first().and_then(Argument::as_expression) else {
                return;
            };
            let command = match string_or_template_literal(command) {
                Some(command) => Element::Word(command),
                None => element(command, Unreadable::Quiet),
            };
            let mut elements = vec![command];
            if let Some(Expression::ArrayExpression(array)) = options.map(unwrap_ts_wrappers) {
                elements.extend(array_elements(array, Unreadable::Quiet));
            }
            let cwd = extract_cwd_from_opts(args, opts_index);
            let launch = argv_launch(&elements, Unreadable::Quiet, &|token| {
                is_file(token, cwd.as_deref())
            });
            (launch, cwd)
        }
        _ => return,
    };
    ctx.push(launch, cwd.as_deref(), Some(call.span.start), out);
}

/// `Bun.spawn([...], opts)` and `Bun.spawn({ cmd: [...] })`.
pub(super) fn bun_spawn(
    call: &CallExpression<'_>,
    ctx: &SpawnContext<'_>,
    out: &mut Vec<SpawnEdge>,
) {
    let Some(first) = call.arguments.first().and_then(Argument::as_expression) else {
        return;
    };
    let (array, cwd) = match unwrap_ts_wrappers(first) {
        Expression::ArrayExpression(array) => (array, extract_cwd_from_opts(&call.arguments, 1)),
        Expression::ObjectExpression(object) => {
            let command = object.properties.iter().find_map(|property| {
                let ObjectPropertyKind::ObjectProperty(property) = property else {
                    return None;
                };
                let is_cmd = matches!(&property.key, PropertyKey::StaticIdentifier(id) if id.name.as_str() == "cmd");
                match unwrap_ts_wrappers(&property.value) {
                    Expression::ArrayExpression(array) if is_cmd => Some(array),
                    _ => None,
                }
            });
            let Some(array) = command else {
                return;
            };
            (array, extract_cwd_from_opts(&call.arguments, 0))
        }
        _ => return,
    };
    let elements = array_elements(array, Unreadable::KeepLink);
    let launch = argv_launch(&elements, Unreadable::KeepLink, &|token| {
        ctx.resolve(token, cwd.as_deref()).is_some()
    });
    ctx.push(launch, cwd.as_deref(), Some(call.span.start), out);
}

fn array_elements(array: &ArrayExpression<'_>, unreadable: Unreadable) -> Vec<Element> {
    array
        .elements
        .iter()
        .filter_map(|item| match item {
            ArrayExpressionElement::SpreadElement(_) => Some(Element::Spread),
            item => item
                .as_expression()
                .map(|expression| element(expression, unreadable)),
        })
        .collect()
}

fn element(expression: &Expression<'_>, unreadable: Unreadable) -> Element {
    let word = match unwrap_ts_wrappers(expression) {
        // Interpolations are dropped only where the remaining text was always
        // linked; elsewhere the word is unknown.
        Expression::TemplateLiteral(template)
            if unreadable == Unreadable::Quiet && !template.expressions.is_empty() =>
        {
            None
        }
        Expression::StaticMemberExpression(member)
            if member.property.name == "execPath"
                && matches!(&member.object, Expression::Identifier(object) if object.name == "process") =>
        {
            // Both `Bun.spawn` forms run under Bun, where this is Bun itself.
            let program = if unreadable == Unreadable::KeepLink {
                "bun"
            } else {
                "node"
            };
            Some(program.to_string())
        }
        expression => string_or_template_literal(expression),
    };
    word.map_or(Element::Unknown, Element::Word)
}
