use crate::test_module::Runner;
use oxc_ast::ast::{CallExpression, Expression, IdentifierReference};
use oxc_semantic::Semantic;
mod bindings;
mod callbacks;
use bindings::binding_name;
use callbacks::{inline_callback, registered_callback};

#[derive(PartialEq, Eq)]
pub(super) enum Registration {
    Test,
    Suite,
    RejectedSuite,
}

impl Runner {
    fn supports_factory(self, modifier: &str) -> bool {
        match self {
            Self::Vitest | Self::Global => !matches!(modifier, "if" | "todoIf"),
            Self::Bun => matches!(modifier, "each" | "if" | "skipIf" | "todoIf"),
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
        ("test" | "it", false, true)
            if runner == Runner::Bun
                && matches!(binding.factory, Some("if" | "skipIf" | "todoIf")) =>
        {
            Registration::Test
        }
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
        if let Some(callback) = registered_callback(semantic, runner, &kind, args) {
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

struct RegistrationBinding<'a> {
    identifier: &'a IdentifierReference<'a>,
    describe: bool,
    factory: Option<&'a str>,
    node_supported: bool,
    todo: bool,
    suite_mode: bool,
    serial_test: bool,
    playwright_only: bool,
    playwright_supported: bool,
}

impl RegistrationBinding<'_> {
    fn supports_runner(&self, runner: Runner) -> bool {
        if self.serial_test {
            return runner == Runner::Bun;
        }
        match runner {
            Runner::Node => self.node_supported,
            Runner::Playwright => self.playwright_supported,
            Runner::Bun | Runner::Vitest => !self.todo && !self.playwright_only && !self.suite_mode,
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
    let mut chain = [""; 3];
    let mut node_supported = true;
    while let Expression::StaticMemberExpression(member) = callee {
        members += 1;
        let name = member.property.name.as_str();
        // A Node suite modifier follows describe: test.describe.only.
        node_supported &= !describe && matches!(name, "only" | "skip" | "describe" | "todo");
        if members <= chain.len() {
            chain[chain.len() - members] = name;
        }
        match name {
            "only" | "skip" | "concurrent" => {}
            "serial" | "parallel" => suite_mode = true,
            "fail" | "fixme" => playwright_only = true,
            "todo" => todo = true,
            modifier @ ("if" | "todoIf" | "skipIf" | "runIf" | "each" | "for") if curried => {
                factory = Some(modifier);
            }
            "describe" if !describe => describe = true,
            _ => return None,
        }
        callee = member.object.get_inner_expression();
    }
    let Expression::Identifier(identifier) = callee else {
        return None;
    };
    if suite_mode && !describe && chain != ["", "", "serial"] {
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
        serial_test: suite_mode && !describe,
        playwright_only,
        playwright_supported: members <= chain.len()
            && matches!(
                chain,
                ["", "", "" | "only" | "skip" | "fail" | "fixme" | "describe"]
                    | ["", "fail", "only"]
                    | [
                        "",
                        "describe",
                        "only" | "skip" | "fixme" | "serial" | "parallel"
                    ]
                    | ["describe", "serial" | "parallel", "only"]
            ),
    })
}
