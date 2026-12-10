use oxc_ast::ast::*;
use oxc_semantic::Semantic;
mod bindings;
use bindings::binding_name;

#[derive(PartialEq, Eq)]
pub(super) enum Registration {
    Test,
    Suite,
    RejectedSuite,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Runner {
    Global,
    Jest,
    Node,
    Playwright,
    Vitest,
}

impl Runner {
    fn supports_factory(self, modifier: &str) -> bool {
        match self {
            Self::Vitest | Self::Global => true,
            Self::Jest => modifier == "each",
            Self::Node | Self::Playwright => false,
        }
    }
}

pub(super) fn registration<'a>(
    semantic: &Semantic<'a>,
    call: &'a CallExpression<'a>,
) -> Option<(Registration, &'a Expression<'a>)> {
    let (callee, curried) = match call.callee.get_inner_expression() {
        Expression::CallExpression(call) if !call.optional => (&call.callee, true),
        Expression::TaggedTemplateExpression(template) => (&template.tag, true),
        callee => (callee, false),
    };
    let binding = registration_binding(callee, curried)?;
    let (name, runner) = binding_name(semantic, binding.identifier)?;
    let kind = match (name.as_ref(), binding.describe, curried) {
        ("test" | "it", false, false) => Registration::Test,
        ("test", true, _) | ("describe", false, _) => Registration::Suite,
        ("suite", false, _) if runner == Runner::Node => Registration::Suite,
        _ => return None,
    };
    let args = call.arguments.as_slice();
    let supported_curry = !curried
        || binding
            .factory
            .is_some_and(|modifier| runner.supports_factory(modifier));
    if supported_curry && binding.supports_runner(runner) {
        if let Some(callback) = registered_callback(runner, &kind, args) {
            return Some((kind, callback));
        }
    }
    if kind == Registration::Suite {
        return args
            .iter()
            .find_map(inline_callback)
            .map(|callback| (Registration::RejectedSuite, callback));
    }
    None
}

fn registered_callback<'a>(
    runner: Runner,
    kind: &Registration,
    args: &'a [Argument<'a>],
) -> Option<&'a Expression<'a>> {
    match args {
        [callback]
            if runner == Runner::Node
                || (runner == Runner::Playwright && *kind == Registration::Suite) =>
        {
            inline_callback(callback)
        }
        [_, callback] => inline_callback(callback),
        [_, second, last] => match runner {
            Runner::Node | Runner::Playwright => inline_callback(last),
            Runner::Vitest | Runner::Global => match inline_callback(second) {
                Some(callback) => callback_with_timeout(callback, last),
                None => inline_callback(last),
            },
            Runner::Jest => callback_with_timeout(inline_callback(second)?, last),
        },
        _ => None,
    }
}

fn callback_with_timeout<'a>(
    callback: &'a Expression<'a>,
    timeout: &'a Argument<'a>,
) -> Option<&'a Expression<'a>> {
    if matches!(
        timeout.as_expression()?.get_inner_expression(),
        Expression::ObjectExpression(_)
            | Expression::ArrayExpression(_)
            | Expression::ArrowFunctionExpression(_)
            | Expression::FunctionExpression(_)
    ) {
        return None;
    }
    Some(callback)
}

fn inline_callback<'a>(arg: &'a Argument<'a>) -> Option<&'a Expression<'a>> {
    let value = arg.as_expression()?.get_inner_expression();
    matches!(
        value,
        Expression::ArrowFunctionExpression(_) | Expression::FunctionExpression(_)
    )
    .then_some(value)
}

struct RegistrationBinding<'a> {
    identifier: &'a IdentifierReference<'a>,
    describe: bool,
    factory: Option<&'a str>,
    node_supported: bool,
    todo: bool,
    suite_mode: bool,
    playwright_only: bool,
    concurrent: bool,
}

impl RegistrationBinding<'_> {
    fn supports_runner(&self, runner: Runner) -> bool {
        match runner {
            Runner::Node => self.node_supported,
            Runner::Playwright => !self.todo && !self.concurrent,
            Runner::Vitest => !self.todo && !self.playwright_only && !self.suite_mode,
            _ => !self.todo && !self.playwright_only,
        }
    }
}

fn registration_binding<'a>(
    mut callee: &'a Expression<'a>,
    curried: bool,
) -> Option<RegistrationBinding<'a>> {
    let mut describe = false;
    let mut factory = None;
    let mut members = 0;
    let mut todo = false;
    let mut suite_mode = false;
    let mut playwright_only = false;
    let mut concurrent = false;
    let mut node_supported = true;
    while let Expression::StaticMemberExpression(member) = callee {
        members += 1;
        let name = member.property.name.as_str();
        // A Node suite modifier follows describe: test.describe.only.
        node_supported &= !describe && matches!(name, "only" | "skip" | "describe" | "todo");
        match name {
            "only" | "skip" => {}
            "concurrent" => concurrent = true,
            "serial" | "parallel" => suite_mode = true,
            "fail" | "fixme" => playwright_only = true,
            "todo" => todo = true,
            modifier @ ("skipIf" | "runIf" | "each" | "for") if curried => factory = Some(modifier),
            "describe" if !describe => describe = true,
            _ => return None,
        }
        callee = member.object.get_inner_expression();
    }
    let Expression::Identifier(identifier) = callee else {
        return None;
    };
    if suite_mode && !describe {
        return None;
    }
    Some(RegistrationBinding {
        identifier,
        describe,
        factory,
        node_supported: node_supported
            && members <= 1 + usize::from(describe)
            && (!todo || (members == 1 && !curried)),
        todo,
        suite_mode,
        playwright_only,
        concurrent,
    })
}
