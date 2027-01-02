// Only follow operands which supply the value. A constructor in a condition,
// a guard or an arbitrary call argument cannot prove the result type.
pub(super) mod possible;
use super::{extract_type_name, BTreeSet, Node};
use possible::parameter_type;

pub(super) enum Candidate<'a> {
    Factory(Node<'a>, bool),
    Branch(String),
    Local(Node<'a>, bool),
}

#[derive(Default)]
pub(super) struct Values<'a> {
    pub types: BTreeSet<String>,
    pub parameter_alias: bool,
    pub candidates: Vec<Candidate<'a>>,
}

pub(super) fn values<'a>(binding: Node<'a>, source: &str) -> Values<'a> {
    let value = binding
        .named_children(&mut binding.walk())
        .filter(|n| !n.is_extra())
        .nth(1);
    expr_values(value, source)
}

pub(super) fn expr_values<'a>(value: Option<Node<'a>>, source: &str) -> Values<'a> {
    let mut result = Values::default();
    let mut stack: Vec<_> = value.into_iter().map(|n| (n, false)).collect();
    let mut uncertain = false;
    while let Some((node, awaited)) = stack.pop() {
        let field = |name| node.child_by_field_name(name);
        let operator = |op| field("operator").is_some_and(|n| n.kind() == op);
        let child = match node.kind() {
            "object_creation_expression" | "cast_expression" => {
                if let Some(ty) = field("type").and_then(|ty| value_type(ty, source, awaited)) {
                    result.types.insert(ty);
                } else {
                    uncertain = true;
                    possible::constructed(node, source, &mut result.candidates);
                }
                None
            }
            "as_expression" => {
                result
                    .types
                    .extend(field("right").and_then(|ty| value_type(ty, source, awaited)));
                None
            }
            "parenthesized_expression"
            | "checked_expression"
            | "with_expression"
            | "ref_expression" => node.named_child(0),
            "assignment_expression" => {
                if operator("??=") {
                    stack.extend(field("left").map(|n| (n, awaited)));
                } else if !operator("=") {
                    uncertain = true;
                }
                field("right")
            }
            "switch_expression" => {
                possible::switch_arms(node, source, awaited, &mut stack, &mut result.candidates);
                None
            }
            "default_expression" | "refvalue_expression" => {
                result
                    .types
                    .extend(field("type").and_then(|ty| value_type(ty, source, awaited)));
                None
            }
            "postfix_unary_expression" if node.child(1).is_some_and(|n| n.kind() == "!") => {
                node.named_child(0)
            }
            "conditional_expression" => {
                stack.extend(field("alternative").map(|n| (n, awaited)));
                field("consequence")
            }
            "binary_expression" if operator("??") => {
                stack.extend(field("right").map(|n| (n, awaited)));
                field("left")
            }
            "await_expression" => {
                stack.extend(node.named_child(0).map(|n| (n, true)));
                None
            }
            "identifier" => {
                if let Some(ty) = parameter_type(node, source, awaited) {
                    result.parameter_alias = true;
                    result.types.insert(ty);
                } else {
                    result.candidates.push(Candidate::Local(node, awaited));
                }
                None
            }
            "invocation_expression" => {
                result.call(node, source, awaited, &mut stack);
                None
            }
            "throw_expression" | "null_literal" => None,
            _ => {
                uncertain = true;
                possible::constructed(node, source, &mut result.candidates);
                None
            }
        };
        stack.extend(child.map(|n| (n, awaited)));
    }
    if uncertain || result.types.len() > 1 || !result.candidates.is_empty() {
        result.candidates.extend(
            std::mem::take(&mut result.types)
                .into_iter()
                .map(Candidate::Branch),
        );
    }
    result
}

impl<'a> Values<'a> {
    fn call(
        &mut self,
        node: Node<'a>,
        source: &str,
        awaited: bool,
        stack: &mut Vec<(Node<'a>, bool)>,
    ) {
        let Some(method) = node.child_by_field_name("function") else {
            return;
        };
        if awaited
            && method
                .child_by_field_name("name")
                .is_some_and(|n| &source[n.byte_range()] == "ConfigureAwait")
        {
            if let Some(task) = method.child_by_field_name("expression") {
                stack.push((task, true));
                return;
            }
        }
        if awaited && is_completed_task(method, source) {
            if let Some(ty) = method
                .child_by_field_name("name")
                .and_then(generic_argument)
            {
                self.types.extend(extract_type_name(ty, source));
            } else if let Some(argument) = completed_task_arg(node) {
                stack.push((argument, false));
            }
        } else {
            possible::constructed(method, source, &mut self.candidates);
            self.candidates.push(Candidate::Factory(method, awaited));
        }
    }
}

pub(super) fn completed_task_arg(call: Node<'_>) -> Option<Node<'_>> {
    let args = call.child_by_field_name("arguments")?;
    let arg = args
        .named_children(&mut args.walk())
        .find(|a| a.kind() == "argument")?;
    arg.named_children(&mut arg.walk())
        .filter(|c| !c.is_extra())
        .last()
}

pub(super) fn value_type(ty: Node<'_>, source: &str, awaited: bool) -> Option<String> {
    let name = extract_type_name(ty, source)?;
    if !awaited {
        return Some(name);
    }
    if !matches!(name.as_str(), "Task" | "ValueTask") {
        return None;
    }
    let ty = if ty.kind() == "nullable_type" {
        ty.named_child(0)?
    } else {
        ty
    };
    let generic = ty.child_by_field_name("name").unwrap_or(ty);
    extract_type_name(generic_argument(generic)?, source)
}

pub(super) fn generic_argument(node: Node<'_>) -> Option<Node<'_>> {
    node.named_child(1)?.named_child(0)
}

pub(super) fn is_completed_task(method: Node<'_>, source: &str) -> bool {
    let Some(owner) = method.child_by_field_name("expression") else {
        return false;
    };
    matches!(
        source[owner.byte_range()].trim_start_matches("global::"),
        "Task" | "ValueTask" | "System.Threading.Tasks.Task" | "System.Threading.Tasks.ValueTask"
    ) && method
        .child_by_field_name("name")
        .and_then(|n| extract_type_name(n, source))
        .as_deref()
        == Some("FromResult")
}
