use super::{children, Node};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Role {
    Test,
    Support,
    Both,
}

pub(super) fn abstract_role(modifiers: Node<'_>, source: &str, kotlin: bool) -> Role {
    for annotation in children(modifiers).filter(|n| n.kind().contains("annotation")) {
        let (name, runner) = if kotlin {
            kotlin_annotation(annotation, source)
        } else {
            let name = annotation.child_by_field_name("name");
            let runner = annotation
                .child_by_field_name("arguments")
                .and_then(|args| children(args).next())
                .map(|arg| arg.child_by_field_name("value").unwrap_or(arg))
                .filter(|literal| literal.kind() == "class_literal")
                .and_then(|literal| children(literal).next());
            (name, runner)
        };
        match name.map(|n| simple_name(n, source)) {
            Some("Suite") => return Role::Test,
            Some("RunWith") => {
                return match runner.map(|n| simple_name(n, source)) {
                    Some("Suite" | "Enclosed" | "Categories") => Role::Test,
                    Some(
                        "Parameterized"
                        | "SpringRunner"
                        | "SpringJUnit4ClassRunner"
                        | "MockitoJUnitRunner"
                        | "JUnit4"
                        | "BlockJUnit4ClassRunner",
                    ) => Role::Support,
                    // Discovery has no resolved runner hierarchy. A custom runner
                    // could extend Suite or supply inherited tests to subclasses.
                    _ => Role::Both,
                };
            }
            _ => {}
        }
    }
    Role::Support
}

fn kotlin_annotation<'a>(node: Node<'a>, source: &str) -> (Option<Node<'a>>, Option<Node<'a>>) {
    let Some(entry) = children(node).next() else {
        return (None, None);
    };
    if entry.kind() != "constructor_invocation" {
        return (Some(entry), None);
    }
    let name = children(entry).find(|n| n.kind() == "user_type");
    // The last child skips a named argument's label. In Runner::class
    // the receiver can itself be a qualified navigation expression.
    let runner = children(entry)
        .find(|n| n.kind() == "value_arguments")
        .and_then(|args| children(args).next())
        .and_then(|arg| children(arg).last())
        .filter(|expr| expr.kind() == "navigation_expression")
        .and_then(|expr| {
            let mut parts = children(expr);
            let receiver = parts.next()?;
            let member = parts.next()?;
            (&source[member.byte_range()] == "class").then_some(receiver)
        });
    (name, runner)
}

fn simple_name<'a>(node: Node<'_>, source: &'a str) -> &'a str {
    source[node.byte_range()]
        .rsplit('.')
        .next()
        .unwrap_or_default()
        .trim()
}
