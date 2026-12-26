use super::parse_helpers::clean_ident;
use tree_sitter::Node;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Parameter {
    label: String,
    defaulted: bool,
    closure: bool,
    variadic: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Argument {
    label: Option<String>,
    trailing: bool,
}

fn label(node: Node<'_>, source: &str) -> String {
    node.child_by_field_name("external_name")
        .or_else(|| node.child_by_field_name("name"))
        .map_or_else(|| "_".into(), |n| clean_ident(&source[n.byte_range()]))
}

pub(super) fn parameters(node: Node<'_>, source: &str) -> Vec<Parameter> {
    let mut cursor = node.walk();
    node.named_children(&mut cursor)
        .filter(|n| n.kind() == "parameter")
        .map(|p| Parameter {
            label: label(p, source),
            defaulted: p.next_sibling().is_some_and(|s| s.kind() == "="),
            closure: p.child_by_field_name("type").is_some_and(accepts_closure),
            variadic: p
                .child(p.child_count().saturating_sub(1))
                .is_some_and(|n| n.kind() == "..."),
        })
        .collect()
}

fn accepts_closure(mut ty: Node<'_>) -> bool {
    while matches!(
        ty.kind(),
        "optional_type" | "tuple_type" | "tuple_type_item"
    ) && ty.named_child_count() == 1
    {
        let Some(inner) = ty.named_child(0) else {
            break;
        };
        ty = inner;
    }
    ty.kind() == "function_type"
}

pub(super) fn arguments(node: Node<'_>, source: &str) -> Vec<Argument> {
    let mut args: Vec<_> = crate::codebase::swift::labeled_args(node, source)
        .into_iter()
        .map(|(label, _)| Argument {
            label: Some(clean_ident(label.as_deref().unwrap_or("_"))),
            trailing: false,
        })
        .collect();
    let mut cursor = node.walk();
    for suffix in node
        .named_children(&mut cursor)
        .filter(|n| n.kind() == "call_suffix")
    {
        let mut children = suffix.walk();
        let mut trailing_label = None;
        for child in suffix.named_children(&mut children) {
            match child.kind() {
                "simple_identifier" => {
                    trailing_label = Some(clean_ident(&source[child.byte_range()]));
                }
                "lambda_literal" | "annotated_lambda" => args.push(Argument {
                    label: trailing_label.take(),
                    trailing: true,
                }),
                _ => {}
            }
        }
    }
    args
}

fn accepts(p: &Parameter, arg: &Argument) -> bool {
    (!arg.trailing || p.closure) && arg.label.as_ref().is_none_or(|name| name == &p.label)
}

pub(super) fn matches(params: &[Parameter], args: &[Argument]) -> bool {
    if params.iter().all(|p| !p.defaulted && !p.variadic) {
        return params.len() == args.len() && params.iter().zip(args).all(|(p, a)| accepts(p, a));
    }
    // A defaulted closure may need to leave the unlabeled trailing
    // argument for a later required parameter. Track every viable prefix.
    let mut viable = vec![false; args.len() + 1];
    viable[0] = true;
    for p in params {
        let mut repeating = false;
        let mut previous = viable[0];
        viable[0] &= p.defaulted || p.variadic;
        for (arg, slot) in args.iter().zip(&mut viable[1..]) {
            let consume = previous && accepts(p, arg);
            repeating = p.variadic && (consume || (repeating && arg.label.as_deref() == Some("_")));
            previous = *slot;
            *slot = consume || repeating || (previous && (p.defaulted || p.variadic));
        }
    }
    viable[args.len()]
}

pub(super) fn signature(scope: &str, params: &[Parameter]) -> String {
    let mut result = format!("{scope}(");
    for p in params {
        result.push_str(&p.label);
        result.push(':');
    }
    result.push(')');
    result
}
