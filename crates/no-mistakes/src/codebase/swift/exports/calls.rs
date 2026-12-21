//! Function signatures and call selectors, so a call credits the overload it selects.
use super::helpers::text;
use tree_sitter::Node;

/// The literal kind of an argument, the only type a call site proves without type inference.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum SwiftLiteral {
    Int,
    Double,
    Bool,
    Str,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct SwiftArg {
    pub(crate) label: Option<String>,
    pub(crate) literal: Option<SwiftLiteral>,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct SwiftCall {
    pub(crate) module: Option<String>,
    pub(crate) name: String,
    pub(crate) args: Vec<SwiftArg>,
    pub(crate) trailing_closure: bool,
}

#[derive(Clone, Debug)]
pub(crate) struct SwiftParam {
    /// The label a caller writes: the external name, or the parameter name; `None` for `_`.
    pub(crate) label: Option<String>,
    pub(crate) ty: String,
    pub(crate) has_default: bool,
    pub(crate) variadic: bool,
}

pub(super) fn decl_params(node: Node<'_>, src: &str) -> Vec<SwiftParam> {
    let mut out: Vec<SwiftParam> = Vec::new();
    let mut cursor = node.walk();
    if !cursor.goto_first_child() {
        return out;
    }
    loop {
        let child = cursor.node();
        if child.kind() == "parameter" {
            out.push(param(child, src));
        } else if cursor.field_name() == Some("default_value") {
            if let Some(last) = out.last_mut() {
                last.has_default = true;
            }
        }
        if !cursor.goto_next_sibling() {
            return out;
        }
    }
}

fn param(node: Node<'_>, src: &str) -> SwiftParam {
    let name = node
        .child_by_field_name("name")
        .map(|n| text(n, src).trim().to_owned());
    let external = node
        .child_by_field_name("external_name")
        .map(|n| text(n, src).trim().to_owned());
    let label = external.or(name).filter(|label| label != "_");
    let ty = node
        .child_by_field_name("type")
        .map(|n| text(n, src).trim().to_owned())
        .unwrap_or_default();
    SwiftParam {
        label,
        ty,
        has_default: false,
        variadic: text(node, src).contains("..."),
    }
}

/// Labeled arguments of a call, whether a trailing closure follows, and each literal's kind.
pub(super) fn call_args(call: Node<'_>, src: &str) -> (Vec<SwiftArg>, bool) {
    let mut args = Vec::new();
    let mut trailing = false;
    let mut cursor = call.walk();
    for suffix in call
        .named_children(&mut cursor)
        .filter(|n| n.kind() == "call_suffix")
    {
        let mut inner = suffix.walk();
        for part in suffix.named_children(&mut inner) {
            match part.kind() {
                "lambda_literal" => trailing = true,
                "value_arguments" => {
                    let mut walk = part.walk();
                    for arg in part
                        .named_children(&mut walk)
                        .filter(|n| n.kind() == "value_argument")
                    {
                        let label = arg
                            .child_by_field_name("name")
                            .map(|n| text(n, src).trim().trim_end_matches(':').trim().to_owned());
                        let literal = arg.child_by_field_name("value").and_then(|v| literal(v));
                        args.push(SwiftArg { label, literal });
                    }
                }
                _ => {}
            }
        }
    }
    (args, trailing)
}

fn literal(value: Node<'_>) -> Option<SwiftLiteral> {
    match value.kind() {
        "integer_literal" => Some(SwiftLiteral::Int),
        "real_literal" => Some(SwiftLiteral::Double),
        "boolean_literal" => Some(SwiftLiteral::Bool),
        "line_string_literal" | "multi_line_string_literal" | "raw_string_literal" => {
            Some(SwiftLiteral::Str)
        }
        _ => None,
    }
}
