use super::{children, Node};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Role {
    Test,
    Support,
    Both,
}

pub(super) fn abstract_role(modifiers: Node<'_>, source: &str, kotlin: bool) -> Role {
    let root = std::iter::successors(Some(modifiers), Node::parent)
        .last()
        .unwrap_or(modifiers);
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
        let Some(name) = name else { continue };
        let annotation_name = imported_name(root, name, source);
        match annotation_name.rsplit('.').next() {
            Some("Suite") => return Role::Test,
            Some("RunWith") => {
                return runner.map_or(Role::Both, |node| {
                    runner_role(&imported_name(root, node, source))
                });
            }
            _ => {}
        }
    }
    Role::Support
}

fn runner_role(name: &str) -> Role {
    match name {
        "Suite"
        | "org.junit.runners.Suite"
        | "Enclosed"
        | "org.junit.experimental.runners.Enclosed"
        | "Categories"
        | "org.junit.experimental.categories.Categories" => Role::Test,
        "Parameterized"
        | "org.junit.runners.Parameterized"
        | "SpringRunner"
        | "org.springframework.test.context.junit4.SpringRunner"
        | "SpringJUnit4ClassRunner"
        | "org.springframework.test.context.junit4.SpringJUnit4ClassRunner"
        | "RobolectricTestRunner"
        | "org.robolectric.RobolectricTestRunner"
        | "JUnit4"
        | "org.junit.runners.JUnit4"
        | "BlockJUnit4ClassRunner"
        | "org.junit.runners.BlockJUnit4ClassRunner" => Role::Support,
        _ => {
            let owner = match name.rsplit_once('.') {
                Some((owner, "StrictStubs" | "Silent" | "Strict")) => owner,
                _ => name,
            };
            match owner {
                "MockitoJUnitRunner"
                | "org.mockito.junit.MockitoJUnitRunner"
                | "org.mockito.runners.MockitoJUnitRunner" => Role::Support,
                // JUnitPlatform can launch suites as well as individual classes.
                // Custom runners may likewise supply either kind of discovery.
                _ => Role::Both,
            }
        }
    }
}

// Resolve only explicit imports. An alias can name a nested class or its owner.
fn imported_name(root: Node<'_>, node: Node<'_>, source: &str) -> String {
    let name = &source[node.byte_range()];
    let first = name.split('.').next().unwrap_or_default().trim();
    for import in children(root).filter(|n| matches!(n.kind(), "import" | "import_declaration")) {
        let mut parts = children(import);
        let Some(path) = parts.next() else { continue };
        let alias = parts.next().unwrap_or(path);
        if simple_name(alias, source) == first {
            return source[path.byte_range()].to_owned() + &name[first.len()..];
        }
    }
    name.to_owned()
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
