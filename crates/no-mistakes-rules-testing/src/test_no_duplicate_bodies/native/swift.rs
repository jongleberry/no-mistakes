use super::super::{extract::TestBody, RULE_ID};
use super::push_block_body;
use crate::xctest::{unknown_type, FileTypes, Owner, Scope, Verdict};
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rule_kernel::syntax::{has_syntax_error, SWIFT_PARSE_FAILURE};
use tree_sitter::{Node, Parser};

/// The test bodies of one file, before it is known which classes are XCTest
/// classes. A body with an owner counts only when that type is one.
#[derive(Default)]
pub struct SwiftBodies {
    bodies: Vec<(TestBody, Option<usize>)>,
    owners: Vec<Owner>,
}

/// The bodies to compare, and the types that could not be judged.
pub struct JudgedBodies {
    pub bodies: Vec<TestBody>,
    pub unknown: Vec<RuleFinding>,
}

pub fn parse(source: &str) -> Result<(FileTypes, SwiftBodies), String> {
    let mut parser = Parser::new();
    parser
        .set_language(&tree_sitter_swift::LANGUAGE.into())
        .expect("compatible Swift grammar");
    let tree = parser
        .parse(source, None)
        .ok_or_else(|| "failed to parse Swift file".to_string())?;
    if has_syntax_error(tree.root_node()) {
        return Err(SWIFT_PARSE_FAILURE.to_string());
    }
    let mut found = SwiftBodies::default();
    walk(tree.root_node(), source, None, &mut found);
    Ok((FileTypes::read(tree.root_node(), source), found))
}

pub(super) fn judge(display: &str, found: SwiftBodies, scope: &Scope<'_>) -> JudgedBodies {
    let verdicts = found
        .owners
        .iter()
        .map(|owner| scope.verdict(owner))
        .collect::<Vec<_>>();
    let mut left_out = vec![false; verdicts.len()];
    let mut bodies = Vec::new();
    for (body, owner) in found.bodies {
        match owner {
            Some(index) if verdicts[index] != Verdict::Yes => left_out[index] = true,
            _ => bodies.push(body),
        }
    }
    let unknown = found
        .owners
        .iter()
        .zip(&verdicts)
        .zip(left_out)
        .filter_map(|((owner, verdict), left_out)| match verdict {
            Verdict::Unknown(gap) if left_out && scope.imports_xctest => Some(unknown_type(
                RULE_ID,
                display,
                owner,
                gap,
                "Its test methods are not compared.",
            )),
            _ => None,
        })
        .collect();
    JudgedBodies { bodies, unknown }
}

fn walk(node: Node<'_>, source: &str, owner: Option<(usize, u32)>, found: &mut SwiftBodies) {
    match node.kind() {
        "class_declaration" => {
            let owner = Some((found.owners.len(), node.start_byte() as u32));
            found.owners.push(Owner::read(node, source));
            let mut cursor = node.walk();
            for child in node.named_children(&mut cursor) {
                walk(child, source, owner, found);
            }
        }
        "function_declaration" => {
            let Some(kind) = test_kind(node, source) else {
                return;
            };
            let index = owner.map(|(index, _)| index);
            if kind == TestKind::XCTest && index.is_none() {
                return;
            }
            let mut bodies = Vec::new();
            push_block_body(node, source, owner.map(|(_, suite)| suite), &mut bodies);
            let needs = index.filter(|_| kind == TestKind::XCTest);
            found
                .bodies
                .extend(bodies.into_iter().map(|body| (body, needs)));
        }
        _ => {
            let mut cursor = node.walk();
            for child in node.named_children(&mut cursor) {
                walk(child, source, owner, found);
            }
        }
    }
}

#[derive(PartialEq)]
enum TestKind {
    SwiftTesting,
    /// A test only when its class is an XCTest class.
    XCTest,
}

/// `None` for a helper or a parameterized test.
fn test_kind(node: Node<'_>, source: &str) -> Option<TestKind> {
    let mut has_swift_test = false;
    let mut parameterized = false;
    for attr in direct_attributes(node) {
        let name = attr
            .named_child(0)
            .and_then(|t| source.get(t.byte_range()))
            .unwrap_or("");
        let short = name.rsplit('.').next().unwrap_or(name).trim();
        if short == "Test" {
            has_swift_test = true;
            let text = source.get(attr.byte_range()).unwrap_or("");
            if text.contains("arguments:") {
                parameterized = true;
            }
        }
    }
    if has_swift_test {
        return (!parameterized).then_some(TestKind::SwiftTesting);
    }
    let name = node
        .child_by_field_name("name")
        .and_then(|n| source.get(n.byte_range()))?;
    if !name.trim_matches('`').starts_with("test") {
        return None;
    }
    let mut cursor = node.walk();
    let has_param = node
        .named_children(&mut cursor)
        .any(|c| c.kind() == "parameter");
    (!has_param).then_some(TestKind::XCTest)
}

pub(crate) fn direct_attributes(node: Node<'_>) -> Vec<Node<'_>> {
    let mut attrs = Vec::new();
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        if child.kind() == "attribute" {
            attrs.push(child);
        } else if child.kind() == "modifiers" {
            let mut inner = child.walk();
            attrs.extend(
                child
                    .named_children(&mut inner)
                    .filter(|n| n.kind() == "attribute"),
            );
        }
    }
    attrs
}
