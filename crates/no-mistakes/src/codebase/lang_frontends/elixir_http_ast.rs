use tree_sitter::Node;

pub(super) fn call_target_name<'a>(call: Node<'_>, source: &'a [u8]) -> Option<&'a str> {
    let target = call.child_by_field_name("target")?;
    (target.kind() == "identifier").then(|| node_text(target, source))?
}

pub(super) fn child_of_kind<'a>(node: Node<'a>, kind: &str) -> Option<Node<'a>> {
    let mut cursor = node.walk();
    let found = node
        .named_children(&mut cursor)
        .find(|child| child.kind() == kind);
    found
}

pub(super) fn is_unclosed_do_block(block: Node<'_>) -> bool {
    let Some(last) = block.child(block.child_count().saturating_sub(1)) else {
        return true;
    };
    last.kind() != "end" || last.is_missing()
}

pub(super) fn first_arg_string(call: Node<'_>, source: &[u8]) -> Option<String> {
    let args = child_of_kind(call, "arguments")?;
    plain_string(args.named_child(0)?, source)
}

pub(super) fn bare_resources_args(call: Node<'_>, source: &[u8]) -> Option<(String, String)> {
    let args = child_of_kind(call, "arguments")?;
    if args.named_child_count() != 2 {
        return None;
    }
    let path = plain_string(args.named_child(0)?, source)?;
    let controller = module_alias(args.named_child(1)?, source)?;
    Some((path, controller))
}

pub(super) fn verb_args(call: Node<'_>, source: &[u8]) -> Option<(String, String, String)> {
    let args = child_of_kind(call, "arguments")?;
    let path = plain_string(args.named_child(0)?, source)?;
    let controller = module_alias(args.named_child(1)?, source)?;
    let action = simple_atom(args.named_child(2)?, source)?;
    Some((path, controller, action))
}

fn plain_string(node: Node<'_>, source: &[u8]) -> Option<String> {
    if node.kind() != "string" {
        return None;
    }
    if node_text(node.child_by_field_name("quoted_start")?, source)? != "\"" {
        return None;
    }
    let mut out = String::new();
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        if child.kind() != "quoted_content" {
            return None;
        }
        out.push_str(node_text(child, source)?);
    }
    (!out.is_empty()).then_some(out)
}

fn module_alias(node: Node<'_>, source: &[u8]) -> Option<String> {
    if node.kind() != "alias" {
        return None;
    }
    let text = node_text(node, source)?;
    (!text.is_empty() && !text.contains(char::is_whitespace)).then(|| text.to_string())
}

fn simple_atom(node: Node<'_>, source: &[u8]) -> Option<String> {
    if node.kind() != "atom" {
        return None;
    }
    let name = node_text(node, source)?.strip_prefix(':')?;
    let first = name.chars().next()?;
    let valid = (first.is_ascii_lowercase() || first == '_')
        && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
    valid.then(|| name.to_string())
}

fn node_text<'a>(node: Node<'_>, source: &'a [u8]) -> Option<&'a str> {
    node.utf8_text(source).ok()
}

pub(super) fn expand_resources(path: &str, controller: &str) -> Vec<(String, String)> {
    let base = path.trim_end_matches('/');
    let member = format!("{base}/:id");
    [
        ("index", base.to_string()),
        ("create", base.to_string()),
        ("new", format!("{base}/new")),
        ("show", member.clone()),
        ("edit", format!("{member}/edit")),
        ("update", member.clone()),
        ("delete", member),
    ]
    .into_iter()
    .map(|(action, path)| (path, format!("{controller}.{action}")))
    .collect()
}
