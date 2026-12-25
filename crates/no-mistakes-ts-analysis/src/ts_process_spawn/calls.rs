//! Launches written as calls.

use super::context::SpawnContext;
use super::launch::{
    argv_launch, is_folder_flag, shell_launch, Element, Launch, ShellWords, Unreadable,
};
use super::literals::{
    callee_name, command_text, is_attached_folder, marked_template, string_or_template_arg,
    string_or_template_literal,
};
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
            let command = args.first().and_then(Argument::as_expression);
            let Some(command) = command.and_then(command_text) else {
                return;
            };
            let cwd = extract_cwd_from_opts(args, 1);
            let launch = shell_launch(ShellWords::of(&command), &|token| {
                is_file(token, cwd.as_deref())
            });
            (launch, cwd)
        }
        "fork" => {
            let launch = Launch::script(string_or_template_arg(args, 0));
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
    let mut elements: Vec<Element> = Vec::new();
    for item in &array.elements {
        if let ArrayExpressionElement::SpreadElement(_) = item {
            elements.push(Element::Spread);
        } else if let Some(expression) = item.as_expression() {
            let folder = matches!(elements.last(), Some(Element::Word(w)) if is_folder_flag(w));
            let marked = folder_word(expression, folder);
            elements.push(marked.unwrap_or_else(|| element(expression, unreadable)));
        }
    }
    elements
}

/// A computed folder keeps its `$`, so it is not read as the rest of its text.
fn folder_word(expression: &Expression<'_>, after_folder_flag: bool) -> Option<Element> {
    let marked = marked_template(unwrap_ts_wrappers(expression))?;
    let attached = marked
        .split_once('=')
        .is_some_and(|(flag, _)| is_folder_flag(flag))
        || is_attached_folder(&marked);
    (after_folder_flag || attached).then_some(Element::Word(marked))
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
