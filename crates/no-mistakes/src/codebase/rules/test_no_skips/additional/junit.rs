use super::trees::{children, field};
use super::{native, AllowKind, Cases};
use tree_sitter::Node;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Framework {
    Junit4,
    Jupiter,
    Kotlin,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Annotation {
    Test(Framework),
    Parameterized,
    Disable(Framework),
}

fn annotation(package: &str, name: &str) -> Option<Annotation> {
    use Annotation::{Disable, Parameterized, Test};
    use Framework::{Junit4, Jupiter, Kotlin};
    Some(match (package, name) {
        ("org.junit", "Test") => Test(Junit4),
        ("org.junit", "Ignore") => Disable(Junit4),
        ("org.junit.jupiter.api", "Test") => Test(Jupiter),
        ("org.junit.jupiter.api", "Disabled") => Disable(Jupiter),
        ("org.junit.jupiter.api", "RepeatedTest")
        | ("org.junit.jupiter.params", "ParameterizedTest") => Parameterized,
        ("kotlin.test", "Test") => Test(Kotlin),
        ("kotlin.test", "Ignore") => Disable(Kotlin),
        _ => return None,
    })
}

fn resolve(raw: &str, imports: &[&str]) -> Option<Annotation> {
    if let Some((package, name)) = raw.rsplit_once('.') {
        return annotation(package, name);
    }
    // A single-type import or Kotlin alias takes precedence over a star import.
    let mut wildcard = None;
    let mut ambiguous = false;
    for item in imports {
        let mut words = item.split_whitespace();
        let Some((package, name)) = words.next().and_then(|path| path.rsplit_once('.')) else {
            continue;
        };
        if name == "*" {
            if let Some(candidate) = annotation(package, raw) {
                ambiguous |= wildcard.is_some_and(|previous| previous != candidate);
                wildcard = Some(candidate);
            }
        } else {
            let imported = match words.next() {
                Some("as") => words.next(),
                _ => Some(name),
            };
            if imported == Some(raw) {
                return annotation(package, name);
            }
        }
    }
    wildcard.filter(|_| !ambiguous)
}

// Local annotation declarations take precedence over imported short names.
// Restrict the search to enclosing scopes so siblings can still use JUnit.
fn local_annotation(node: Node<'_>, source: &str, raw: &str) -> bool {
    std::iter::successors(node.parent(), Node::parent)
        .filter(|scope| matches!(scope.kind(), "program" | "source_file" | "class_body"))
        .any(|scope| {
            children(scope).any(|decl| {
                matches!(
                    decl.kind(),
                    "annotation_type_declaration" | "class_declaration"
                ) && field(decl, "name", source) == raw
            })
        })
}

fn annotations(node: Node<'_>, source: &str, imports: &[&str]) -> Vec<(usize, Annotation)> {
    let Some(modifiers) = children(node).find(|n| n.kind() == "modifiers") else {
        return Vec::new();
    };
    children(modifiers)
        .filter(|n| matches!(n.kind(), "annotation" | "marker_annotation"))
        .filter_map(|attr| {
            let raw = source[attr.byte_range()]
                .trim_start_matches('@')
                .split('(')
                .next()?
                .trim();
            let annotation = resolve(raw, imports)?;
            if !raw.contains('.') && local_annotation(node, source, raw) {
                return None;
            }
            Some((attr.start_position().row + 1, annotation))
        })
        .collect()
}

fn matches_test(attrs: &[(usize, Annotation)], framework: Framework) -> bool {
    attrs.iter().any(|(_, attr)| {
        *attr == Annotation::Test(framework)
            || (*attr == Annotation::Parameterized && framework == Framework::Jupiter)
    })
}

fn class_has_test(node: Node<'_>, source: &str, imports: &[&str], framework: Framework) -> bool {
    children(node)
        .filter(|n| n.kind() == "class_body")
        .flat_map(children)
        .filter(|n| matches!(n.kind(), "method_declaration" | "function_declaration"))
        .any(|method| matches_test(&annotations(method, source, imports), framework))
}

pub(super) fn junit(node: Node<'_>, source: &str, imports: &[&str], cases: &mut Cases) {
    let attrs = annotations(node, source, imports);
    for &(line, attr) in &attrs {
        let Annotation::Disable(framework) = attr else {
            continue;
        };
        let applies = if node.kind() == "class_declaration" {
            class_has_test(node, source, imports, framework)
        } else {
            matches_test(&attrs, framework)
        };
        if applies {
            match framework {
                Framework::Jupiter => cases.skip(line, AllowKind::Disabled, "Disabled"),
                Framework::Kotlin | Framework::Junit4 => {
                    cases.skip(line, AllowKind::Ignore, "Ignore");
                }
            }
        }
    }
    let test = attrs
        .iter()
        .any(|(_, attr)| matches!(attr, Annotation::Test(_)));
    let params = attrs
        .iter()
        .any(|(_, attr)| *attr == Annotation::Parameterized);
    if test && !params {
        let body = node.child_by_field_name("body").or_else(|| {
            children(node)
                .find(|n| n.kind() == "function_body")
                .and_then(|n| n.named_child(0))
        });
        if let Some(body) = body {
            cases.bodies.extend(native::block_body(
                body,
                source,
                node.start_position().row + 1,
                field(node, "name", source).to_owned(),
                node.parent().map(|n| n.start_byte() as u32),
            ));
        }
    }
}
