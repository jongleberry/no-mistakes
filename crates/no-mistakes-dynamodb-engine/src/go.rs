mod batch;
mod bounds;
mod delay;
mod exhaustion;
mod literal;
mod paginator;
mod response;
mod retry;
pub mod syntax;
mod unresolved;
use super::facts::{DynamoFileFacts, DynamoLanguage, DynamoOperationFact, StaticValue};
use syntax::{
    arg, binding, calls, children, functions, imports, literal, scope_end, selector, stable, text,
};
use tree_sitter::Node;

const SDK: &str = "github.com/aws/aws-sdk-go-v2/service/dynamodb";
const AWS: &str = "github.com/aws/aws-sdk-go-v2/aws";

pub fn extract(file: &str, source: &str, root: Option<Node<'_>>) -> DynamoFileFacts {
    let mut facts = DynamoFileFacts {
        file: file.into(),
        language: DynamoLanguage::Go,
        operations: vec![],
        unresolved_send_lines: vec![],
        parse_error: None,
    };
    let Some(root) = root.filter(|r| !r.has_error()) else {
        if source.contains(SDK) {
            facts.parse_error = Some("Could not parse Go source".into());
        }
        return facts;
    };
    let packages = imports(root, source);
    let package = packages.iter().find(|(_, path)| *path == SDK).map(|p| p.0);
    let require_origin = package.is_none() || packages.iter().any(|p| p.1 == "database/sql");
    for function in functions(root) {
        let sdk = package.filter(|name| stable(function, source, name, None));
        let aws = packages
            .iter()
            .find(|(name, path)| *path == AWS && stable(function, source, name, None))
            .map(|p| p.0);
        let mut clients = Vec::new();
        let mut origins =
            require_origin.then(|| unresolved::Origins::new(function, source, &packages));
        for invocation in calls(function) {
            if let Some(origins) = &mut origins {
                origins.observe(invocation, function, source);
            }
            let unresolved = |facts: &mut DynamoFileFacts| {
                if unresolved::possible_read(invocation, source, sdk, origins.as_ref()) {
                    facts
                        .unresolved_send_lines
                        .push(invocation.start_position().row + 1);
                }
            };
            let (Some(sdk), Some((receiver, method))) = (sdk, selector(invocation, source)) else {
                unresolved(&mut facts);
                continue;
            };
            if receiver == sdk && matches!(method, "New" | "NewFromConfig") {
                if let Some(id) = binding(invocation)
                    .filter(|id| stable(function, source, text(*id, source), Some(*id)))
                {
                    clients.push((text(id, source), scope_end(id)));
                }
                continue;
            }
            let Some(read) = paginator::read(function, invocation, source, sdk, &clients) else {
                unresolved(&mut facts);
                continue;
            };
            let Some(body) = arg(invocation, 1).and_then(|n| input(n, source, sdk, read.method))
            else {
                facts.unresolved_send_lines.push(read.line);
                continue;
            };
            let mut op =
                DynamoOperationFact::new(DynamoLanguage::Go, file.into(), read.line, read.kind);
            op.pagination = read.pagination;
            op.in_loop = read.loop_range.is_some();
            op.loop_iteration_uncertain = read.loop_range == Some(false);
            for field in children(body) {
                if let Some((key, value)) = batch::pair(field, source) {
                    apply(&mut op, key, value, source, aws);
                }
            }
            retry::apply(&mut op, invocation, body, function, source, &packages);
            facts.operations.push(op);
        }
    }
    facts
}

fn input<'a>(node: Node<'a>, source: &str, sdk: &str, method: &str) -> Option<Node<'a>> {
    if node.kind() != "unary_expression" || text(node.child(0)?, source) != "&" {
        return None;
    }
    let composite = node.named_child(0)?;
    let ty = composite.child_by_field_name("type")?;
    if text(ty, source) != format!("{sdk}.{method}Input") {
        return None;
    }
    composite.child_by_field_name("body")
}

fn apply(
    op: &mut DynamoOperationFact,
    key: &str,
    value: Node<'_>,
    source: &str,
    aws: Option<&str>,
) {
    let helper = selector(value, source)
        .filter(|(pkg, _)| Some(*pkg) == aws)
        .map(|p| p.1);
    let inner = arg(value, 0);
    let string = || {
        inner
            .filter(|_| helper == Some("String"))
            .and_then(|v| literal(v, source))
            .map(|v| StaticValue::Known(v.to_owned()))
            .unwrap_or_default()
    };
    match key {
        "TableName" => op.table = string(),
        "RequestItems" | "TransactItems" | "Key" | "Item" => {
            batch::apply(op, key, value, source, aws);
        }
        "IndexName" => {
            op.index_name_specified = true;
            op.index_name = string();
            op.index_name_uncertain = op.index_name.known().is_none();
        }
        "KeyConditionExpression" => op.key_condition_expression = string(),
        "FilterExpression" => {
            op.filter_expression = string();
            op.filter_expression_present = value.kind() != "nil";
        }
        "Limit" if helper == Some("Int32") => {
            if let Some(limit) = inner.and_then(|n| text(n, source).parse().ok()) {
                op.limit = StaticValue::Known(limit);
            }
        }
        "ConsistentRead" => {
            op.consistent_read = inner
                .filter(|_| helper == Some("Bool"))
                .and_then(|n| text(n, source).parse().ok())
                .map(StaticValue::Known)
                .unwrap_or_default();
            op.consistent_read_uncertain = op.consistent_read.known().is_none();
        }
        "ExpressionAttributeNames" => apply_attribute_names(op, value, source),
        _ => {}
    }
}

fn apply_attribute_names(op: &mut DynamoOperationFact, value: Node<'_>, source: &str) {
    op.expression_attribute_names.clear();
    if value.kind() == "nil" {
        op.expression_attribute_names_uncertain = false;
        return;
    }
    let Some(body) = (value.kind() == "composite_literal")
        .then(|| value.child_by_field_name("type"))
        .flatten()
        .filter(|ty| ty.kind() == "map_type")
        .and_then(|_| value.child_by_field_name("body"))
    else {
        op.expression_attribute_names_uncertain = true;
        return;
    };
    let mut uncertain = false;
    let entry_literal = |entry: Node<'_>, idx| {
        (entry.kind() == "keyed_element")
            .then(|| entry.named_child(idx))
            .flatten()
            .and_then(|n| n.named_child(0))
            .and_then(|n| literal(n, source))
    };
    for entry in children(body) {
        match (entry_literal(entry, 0), entry_literal(entry, 1)) {
            (Some(k), Some(v)) => {
                op.expression_attribute_names
                    .insert(k.to_owned(), v.to_owned());
            }
            (Some(k), None) => {
                op.expression_attribute_names.remove(k);
                uncertain = true;
            }
            (None, _) => {
                op.expression_attribute_names.clear();
                uncertain = true;
            }
        }
    }
    op.expression_attribute_names_uncertain = uncertain;
}
