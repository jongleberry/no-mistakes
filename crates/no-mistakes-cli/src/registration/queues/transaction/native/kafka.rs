use super::{arg, children, text, walk, Hit, Node, Targets, GO, RUST};
use no_mistakes_core::codebase::lang_frontends::topic_identity;
use no_mistakes_dynamodb_engine::go::syntax::{
    calls, executable, functions, imports, literal, selector, stable,
};

fn go_send(send: Node<'_>, s: &str, sdk: &str) -> Option<String> {
    let fun = send.child_by_field_name("function")?;
    if text(fun.child_by_field_name("field")?, s) != GO.1 || arg(send, 1).is_none() {
        return None;
    }
    let writer = fun.child_by_field_name("operand")?;
    if selector(writer, s) != Some((sdk, "NewWriter")) {
        return None;
    }
    let config = arg(writer, 0)?;
    if text(config.child_by_field_name("type")?, s) != format!("{sdk}.WriterConfig") {
        return None;
    }
    let mut cluster = None;
    let mut topic = None;
    for field in children(config.child_by_field_name("body")?) {
        let value = children(field.child_by_field_name("value")?).next()?;
        match text(field.child_by_field_name("key")?, s) {
            "Topic" => topic = literal(value, s),
            "Brokers" => {
                let body = value.child_by_field_name("body")?;
                if children(body).count() != 1 {
                    return None;
                }
                cluster = literal(children(children(body).next()?).next()?, s);
            }
            _ => {}
        }
    }
    identity(cluster?, topic?)
}

fn identity(cluster: &str, topic: &str) -> Option<String> {
    (!cluster.trim().is_empty() && !topic.is_empty() && !topic.contains(':'))
        .then(|| topic_identity(Some(cluster), topic))
}

pub(super) fn go(root: Node<'_>, s: &str, t: &Targets<'_>) -> Vec<Hit> {
    let packages = imports(root, s);
    let mut hits = Vec::new();
    let Some(&(sdk, _)) = packages.iter().find(|(_, p)| *p == GO.0) else {
        return hits;
    };
    // The package declaration differs from the last import path component.
    let sdk = if sdk == "kafka-go" { "kafka" } else { sdk };
    for function in functions(root) {
        if !stable(function, s, sdk, None) {
            continue;
        }
        for call in calls(function) {
            let Some((receiver, method)) = selector(call, s) else {
                continue;
            };
            let Some(&(_, module)) = packages.iter().find(|(name, _)| *name == receiver) else {
                continue;
            };
            let Some(&index) = t.transactions.get(&(module, method)) else {
                continue;
            };
            let Some(cb) = arg(call, index).filter(|n| n.kind() == "func_literal") else {
                continue;
            };
            if !package_visible(function, call, s, receiver) {
                continue;
            }
            for send in executable(cb, true) {
                if let Some(target) = go_send(send, s, sdk) {
                    hits.push((send.start_position().row + 1, GO.1.into(), target));
                }
            }
        }
    }
    hits
}

fn receiver<'a>(call: Node<'a>, s: &str, method: &str) -> Option<Node<'a>> {
    let fun = call.child_by_field_name("function")?;
    let field = if fun.kind() == "generic_function" {
        fun.child_by_field_name("function")?
    } else {
        fun
    };
    (text(field.child_by_field_name("field")?, s) == method)
        .then(|| field.child_by_field_name("value"))?
}

fn string<'s>(node: Node<'_>, s: &'s str) -> Option<&'s str> {
    let value = text(node, s).strip_prefix('"')?.strip_suffix('"')?;
    (node.kind() == "string_literal" && !value.contains('\\')).then_some(value)
}

fn rust_send(send: Node<'_>, s: &str) -> Option<String> {
    let unwrap = receiver(send, s, RUST.1)?;
    let create = receiver(unwrap, s, "unwrap")?;
    let generic = create.child_by_field_name("function")?;
    if text(generic.child_by_field_name("type_arguments")?, s)
        != "<::rdkafka::producer::FutureProducer>"
    {
        return None;
    }
    let set = receiver(create, s, "create")?;
    let new = receiver(set, s, "set")?;
    if text(new, s) != "::rdkafka::ClientConfig::new()"
        || string(arg(set, 0)?, s) != Some("bootstrap.servers")
    {
        return None;
    }
    let cluster = string(arg(set, 1)?, s)?;
    let mut record = arg(send, 0)?;
    while let Some(inner) = receiver(record, s, "key").or_else(|| receiver(record, s, "payload")) {
        record = inner;
    }
    if text(record.child_by_field_name("function")?, s) != "::rdkafka::producer::FutureRecord::to" {
        return None;
    }
    identity(cluster, string(arg(record, 0)?, s)?)
}

pub(super) fn rust(root: Node<'_>, s: &str, t: &Targets<'_>) -> Vec<Hit> {
    let mut hits = Vec::new();
    for node in walk(root, &[]) {
        let Some(fun) = node.child_by_field_name("function") else {
            continue;
        };
        let Some(api) = text(fun, s).rsplit_once("::") else {
            continue;
        };
        let Some(&index) = t.transactions.get(&api) else {
            continue;
        };
        let Some(body) = arg(node, index)
            .filter(|n| n.kind() == "closure_expression")
            .and_then(|n| n.child_by_field_name("body"))
        else {
            continue;
        };
        for send in walk(
            body,
            &["closure_expression", "async_block", "function_item"],
        ) {
            if let Some(target) = rust_send(send, s) {
                hits.push((send.start_position().row + 1, RUST.1.into(), target));
            }
        }
    }
    hits
}

// A parameter inside the transaction callback cannot shadow its enclosing call.
// Reject earlier non-selector bindings only where their scope contains the call.
fn package_visible(function: Node<'_>, call: Node<'_>, s: &str, name: &str) -> bool {
    let mut stack = vec![function];
    while let Some(node) = stack.pop() {
        if node.start_byte() >= call.start_byte()
            || (matches!(node.kind(), "block" | "func_literal")
                && node.end_byte() <= call.start_byte())
        {
            continue;
        }
        if node.kind() == "identifier"
            && text(node, s) == name
            && !node
                .parent()
                .is_some_and(|p| p.kind() == "selector_expression")
        {
            return false;
        }
        stack.extend(children(node));
    }
    true
}
