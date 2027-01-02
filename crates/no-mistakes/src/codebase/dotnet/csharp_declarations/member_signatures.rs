use super::visibility::has_modifier;
use tree_sitter::Node;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum MemberSignature {
    Property,
    Method {
        type_arity: usize,
        params: Vec<String>,
    },
    Unreadable,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct MemberDecl {
    pub(crate) contract_index: usize,
    pub(crate) public: bool,
    pub(crate) is_override: bool,
    pub(crate) signature: MemberSignature,
}

pub(super) fn is_public_member(member: Node<'_>, source: &str, in_interface: bool) -> bool {
    if in_interface {
        !["private", "protected", "internal"]
            .iter()
            .any(|modifier| has_modifier(member, source, modifier))
    } else {
        has_modifier(member, source, "public")
    }
}

pub(super) fn extract_signature(member: Node<'_>, source: &str) -> MemberSignature {
    if member.kind() == "property_declaration" {
        return MemberSignature::Property;
    }
    if member.kind() != "method_declaration" {
        return MemberSignature::Unreadable;
    }
    let type_arity = member
        .named_children(&mut member.walk())
        .find(|child| child.kind() == "type_parameter_list")
        .map_or(0, |list| {
            list.named_children(&mut list.walk())
                .filter(|child| child.kind() == "type_parameter")
                .count()
        });
    let Some(list) = member.child_by_field_name("parameters") else {
        return MemberSignature::Unreadable;
    };
    if list.has_error() {
        return MemberSignature::Unreadable;
    }
    let inlined_type = list.child_by_field_name("type");
    let inlined_name = list.child_by_field_name("name");
    let mut params = Vec::new();
    for child in list.named_children(&mut list.walk()) {
        if child.kind() == "comment" {
            continue;
        }
        if child.kind() == "parameter" {
            let Some(param) = format_parameter(child, source) else {
                return MemberSignature::Unreadable;
            };
            params.push(param);
        } else if inlined_type == Some(child) && inlined_name.is_some() {
            if child.has_error() {
                return MemberSignature::Unreadable;
            }
            params.push(normalize_type(&source[child.byte_range()]));
        } else if inlined_name == Some(child) && inlined_type.is_some() {
            continue;
        } else {
            return MemberSignature::Unreadable;
        }
    }
    MemberSignature::Method { type_arity, params }
}

fn format_parameter(param: Node<'_>, source: &str) -> Option<String> {
    if param.has_error() {
        return None;
    }
    let ty = param.child_by_field_name("type")?;
    if ty.has_error() {
        return None;
    }
    let normalized = normalize_type(&source[ty.byte_range()]);
    let mode = param.children(&mut param.walk()).find_map(|child| {
        if matches!(child.kind(), "modifier" | "ref" | "out" | "in") {
            match &source[child.byte_range()] {
                "ref" => Some("ref"),
                "out" => Some("out"),
                "in" => Some("in"),
                _ => None,
            }
        } else {
            None
        }
    });
    Some(match mode {
        Some(mode) => format!("{mode}:{normalized}"),
        None => normalized,
    })
}

fn normalize_type(raw: &str) -> String {
    let collapsed = raw.split_whitespace().collect::<Vec<_>>().join(" ");
    let stripped = collapsed.trim_start_matches("global::");
    match stripped {
        "System.Int32" | "Int32" => "int".to_owned(),
        "System.String" | "String" => "string".to_owned(),
        "System.Boolean" | "Boolean" => "bool".to_owned(),
        "System.Int64" | "Int64" => "long".to_owned(),
        "System.Double" | "Double" => "double".to_owned(),
        "System.Object" | "Object" => "object".to_owned(),
        other => other.to_owned(),
    }
}
