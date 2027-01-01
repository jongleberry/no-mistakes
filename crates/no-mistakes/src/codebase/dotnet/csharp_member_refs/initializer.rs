// Only follow operands which supply the value. A constructor in a condition,
// a lambda body or an arbitrary call argument cannot type the result.
use super::{extract_type_name, BTreeSet, Node};

pub(super) enum Candidate<'a> {
    Factory(Node<'a>, bool),
    Branch(String),
}

#[derive(Default)]
pub(super) struct Values<'a> {
    pub types: BTreeSet<String>,
    pub candidates: Vec<Candidate<'a>>,
}

pub(super) fn values<'a>(binding: Node<'a>, source: &str) -> Values<'a> {
    let mut result = Values::default();
    let mut stack = Vec::new();
    let mut branched = false;
    if let Some(value) = binding.named_child(1) {
        stack.push((value, false));
    }
    while let Some((node, awaited)) = stack.pop() {
        let field = |name| node.child_by_field_name(name);
        let operator = |op| field("operator").is_some_and(|n| n.kind() == op);
        let child = match node.kind() {
            "object_creation_expression" | "cast_expression" => {
                result
                    .types
                    .extend(field("type").and_then(|ty| value_type(ty, source, awaited)));
                None
            }
            "as_expression" => {
                result
                    .types
                    .extend(field("right").and_then(|ty| value_type(ty, source, awaited)));
                None
            }
            "parenthesized_expression" => node.named_child(0),
            "postfix_unary_expression" if node.child(1).is_some_and(|n| n.kind() == "!") => {
                node.named_child(0)
            }
            "conditional_expression" => {
                branched = true;
                stack.extend(field("alternative").map(|n| (n, awaited)));
                field("consequence")
            }
            "binary_expression" if operator("??") => {
                branched = true;
                stack.extend(field("right").map(|n| (n, awaited)));
                field("left")
            }
            "await_expression" => {
                stack.extend(node.named_child(0).map(|n| (n, true)));
                None
            }
            "identifier" if awaited || branched => {
                result.types.extend(parameter_type(node, source, awaited));
                None
            }
            "invocation_expression" => {
                result.call(node, source, awaited, &mut stack);
                None
            }
            _ => None,
        };
        stack.extend(child.map(|n| (n, awaited)));
    }
    if result.types.len() > 1 || !result.candidates.is_empty() {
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
        if awaited && is_completed_task(method, source) {
            if let Some(ty) = method
                .child_by_field_name("name")
                .and_then(generic_argument)
            {
                self.types.extend(extract_type_name(ty, source));
            } else if let Some(argument) = node
                .child_by_field_name("arguments")
                .and_then(|a| a.named_child(0))
                .and_then(|a| a.named_child(0))
            {
                stack.push((argument, false));
            }
        } else if matches!(method.kind(), "identifier" | "member_access_expression") {
            self.candidates.push(Candidate::Factory(method, awaited));
        }
    }
}

pub(super) fn value_type(ty: Node<'_>, source: &str, awaited: bool) -> Option<String> {
    let name = extract_type_name(ty, source)?;
    if !awaited {
        return Some(name);
    }
    if !matches!(name.as_str(), "Task" | "ValueTask") {
        return None;
    }
    let generic = ty.child_by_field_name("name").unwrap_or(ty);
    extract_type_name(generic_argument(generic)?, source)
}

fn generic_argument(node: Node<'_>) -> Option<Node<'_>> {
    node.named_child(1)?.named_child(0)
}

fn is_completed_task(method: Node<'_>, source: &str) -> bool {
    let Some(owner) = method.child_by_field_name("expression") else {
        return false;
    };
    matches!(
        &source[owner.byte_range()],
        "Task" | "ValueTask" | "System.Threading.Tasks.Task" | "System.Threading.Tasks.ValueTask"
    ) && method
        .child_by_field_name("name")
        .and_then(|n| extract_type_name(n, source))
        .as_deref()
        == Some("FromResult")
}

fn parameter_type(node: Node<'_>, source: &str, awaited: bool) -> Option<String> {
    let mut current = node.parent()?;
    while !matches!(
        current.kind(),
        "method_declaration"
            | "local_function_statement"
            | "lambda_expression"
            | "constructor_declaration"
    ) {
        current = current.parent()?;
    }
    let parameters = current.child_by_field_name("parameters")?;
    let mut cursor = parameters.walk();
    let param = parameters.named_children(&mut cursor).find(|p| {
        p.child_by_field_name("name")
            .is_some_and(|n| source[n.byte_range()] == source[node.byte_range()])
    })?;
    value_type(param.child_by_field_name("type")?, source, awaited)
}
