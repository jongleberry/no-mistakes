use super::parse_helpers::{clean_ident, infer_call_constructed_type};
use super::types::SwiftCallKind;
use tree_sitter::Node;

pub(super) fn extract_call_kind(callee: Node<'_>, source: &str) -> (String, SwiftCallKind) {
    let source_callee = source[callee.byte_range()].trim().to_string();
    let kind = match callee.kind() {
        "simple_identifier" | "type_identifier" => SwiftCallKind::Bare {
            name: clean_ident(&source_callee),
        },
        "navigation_expression" => match extract_navigation(callee, source) {
            Some((chain, constructed, is_self, member)) => SwiftCallKind::Member {
                receiver_chain: chain,
                receiver_constructed_type: constructed,
                is_self,
                member,
            },
            None => SwiftCallKind::Unknown,
        },
        _ => SwiftCallKind::Unknown,
    };
    (source_callee, kind)
}

pub(super) fn extract_navigation(
    node: Node<'_>,
    source: &str,
) -> Option<(Vec<String>, Option<String>, bool, String)> {
    let target = node.child_by_field_name("target")?;
    let suffix = node.child_by_field_name("suffix")?;
    let member = clean_ident(source[suffix.byte_range()].trim_start_matches('.'));
    if member.is_empty() {
        return None;
    }
    match target.kind() {
        "self_expression" => Some((Vec::new(), None, true, member)),
        "simple_identifier" | "type_identifier" => Some((
            vec![clean_ident(&source[target.byte_range()])],
            None,
            false,
            member,
        )),
        "call_expression" => Some((
            Vec::new(),
            infer_call_constructed_type(target, source),
            false,
            member,
        )),
        "navigation_expression" => {
            let mut chain = Vec::new();
            let mut cur = target;
            while cur.kind() == "navigation_expression" {
                if let Some(s) = cur.child_by_field_name("suffix") {
                    chain.push(clean_ident(source[s.byte_range()].trim_start_matches('.')));
                }
                let Some(next) = cur.child_by_field_name("target") else {
                    break;
                };
                cur = next;
            }
            if matches!(cur.kind(), "simple_identifier" | "type_identifier") {
                chain.push(clean_ident(&source[cur.byte_range()]));
            } else if cur.kind() == "self_expression" {
                chain.reverse();
                return Some((chain, None, true, member));
            } else {
                return None;
            }
            chain.reverse();
            Some((chain, None, false, member))
        }
        _ => None,
    }
}

pub(super) fn swift_node_scope(node: Node<'_>, source: &str) -> (Option<String>, bool) {
    let (mut parts, mut inside_body, mut current) = (Vec::new(), false, node.parent());
    while let Some(parent) = current {
        match parent.kind() {
            "function_body" | "class_body" | "enum_class_body" | "protocol_body" => {
                inside_body = true;
            }
            "function_declaration" | "class_declaration" | "protocol_declaration" => {
                if let Some(n) = parent.child_by_field_name("name") {
                    parts.push(clean_ident(&source[n.byte_range()]));
                }
            }
            "init_declaration" => parts.push("init".to_string()),
            "import_declaration" | "typealias_declaration" => return (None, true),
            _ => {}
        }
        current = parent.parent();
    }
    if parts.is_empty() {
        return (None, true);
    }
    parts.reverse();
    (Some(parts.join(".")), !inside_body)
}
