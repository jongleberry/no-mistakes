use super::{filter_findings, AllowKind, Options, RULE_ID};
use crate::xctest::{unknown_type, FileTypes, Owner, Scope, Verdict};
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rule_kernel::syntax::{has_syntax_error, SWIFT_PARSE_FAILURE};
use tree_sitter::{Node, Parser};

mod directives;
use directives::{scan_swift_testing_attrs, scan_xctest_skips};

type Raw = Vec<(AllowKind, RuleFinding)>;

/// The skips of one file, before it is known which classes are XCTest classes.
pub struct SwiftSkips {
    display: String,
    certain: Vec<RuleFinding>,
    by_type: Vec<(Owner, Vec<RuleFinding>)>,
}

/// The skips of one file, and the types that could not be judged.
#[derive(Clone, Default)]
pub struct JudgedSkips {
    pub findings: Vec<RuleFinding>,
    pub unknown: Vec<RuleFinding>,
}

#[derive(Default)]
struct Found {
    certain: Raw,
    by_type: Vec<(Owner, Raw)>,
}

pub fn parse(
    display: &str,
    source: &str,
    options: &Options,
) -> Result<(FileTypes, SwiftSkips), String> {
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
    let mut found = Found::default();
    walk(tree.root_node(), display, source, None, &mut found);
    let skips = SwiftSkips {
        display: display.to_string(),
        certain: filter_findings(found.certain, options),
        by_type: found
            .by_type
            .into_iter()
            .map(|(owner, raw)| (owner, filter_findings(raw, options)))
            .collect(),
    };
    Ok((FileTypes::read(tree.root_node(), source), skips))
}

pub(super) fn judge(skips: SwiftSkips, scope: &Scope<'_>) -> JudgedSkips {
    let mut judged = JudgedSkips {
        findings: skips.certain,
        unknown: Vec::new(),
    };
    for (owner, findings) in skips.by_type {
        // Without a skip in it, the kind of the class changes nothing.
        if findings.is_empty() {
            continue;
        }
        match scope.verdict(&owner) {
            Verdict::Yes => judged.findings.extend(findings),
            Verdict::Unknown(gap) if scope.imports_xctest => judged.unknown.push(unknown_type(
                RULE_ID,
                &skips.display,
                &owner,
                &gap,
                "Skips in its test methods are not reported.",
            )),
            Verdict::Unknown(_) | Verdict::No => {}
        }
    }
    judged
}

fn walk(node: Node<'_>, display: &str, source: &str, owner: Option<usize>, out: &mut Found) {
    match node.kind() {
        "class_declaration" => {
            scan_swift_testing_attrs(node, display, source, &mut out.certain);
            let owner = Some(out.by_type.len());
            out.by_type.push((Owner::read(node, source), Vec::new()));
            let mut cursor = node.walk();
            for child in node.named_children(&mut cursor) {
                walk(child, display, source, owner, out);
            }
            return;
        }
        "function_declaration" => {
            let has_test_attr = scan_swift_testing_attrs(node, display, source, &mut out.certain);
            let name = node
                .child_by_field_name("name")
                .and_then(|n| source.get(n.byte_range()))
                .unwrap_or("")
                .trim_matches('`');
            let xctest_name =
                name.starts_with("test") || matches!(name, "setUp" | "setUpWithError");
            let target = if has_test_attr {
                Some(&mut out.certain)
            } else {
                owner
                    .filter(|_| xctest_name)
                    .map(|index| &mut out.by_type[index].1)
            };
            if let Some((target, body)) = target.zip(node.child_by_field_name("body")) {
                scan_xctest_skips(body, display, source, target);
            }
            return;
        }
        _ => {}
    }
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        walk(child, display, source, owner, out);
    }
}
