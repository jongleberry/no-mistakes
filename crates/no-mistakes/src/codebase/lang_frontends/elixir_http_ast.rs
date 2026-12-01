use tree_sitter::Node;

pub(super) fn call_target_name<'a>(call: Node<'_>, source: &'a str) -> Option<&'a str> {
    call.child_by_field_name("target")
        .filter(|target| target.kind() == "identifier")
        .map(|target| node_text(target, source))
}

pub(super) fn child_of_kind<'a>(node: Node<'a>, kind: &str) -> Option<Node<'a>> {
    let mut cursor = node.walk();
    let found = node
        .named_children(&mut cursor)
        .find(|child| child.kind() == kind);
    found
}

pub(super) fn is_unclosed_do_block(block: Node<'_>) -> bool {
    block
        .child(block.child_count().saturating_sub(1))
        .is_none_or(|last| last.kind() != "end" || last.is_missing())
}

pub(super) fn keyword_body<'a>(call: Node<'a>, source: &str) -> Option<Node<'a>> {
    let arguments = child_of_kind(call, "arguments")?;
    let keywords = child_of_kind(arguments, "keywords")?;
    let mut cursor = keywords.walk();
    let body = keywords.named_children(&mut cursor).find_map(|pair| {
        let key = pair.child_by_field_name("key")?;
        (node_text(key, source).trim_end() == "do:")
            .then(|| pair.child_by_field_name("value"))
            .flatten()
    });
    body
}

pub(super) fn first_arg_string(call: Node<'_>, source: &str) -> Option<String> {
    let args = child_of_kind(call, "arguments")?;
    let mut cursor = args.walk();
    let first = args
        .named_children(&mut cursor)
        .find(|arg| !arg.is_extra())?;
    plain_string(first, source)
}

pub(super) fn bare_resources_args(call: Node<'_>, source: &str) -> Option<(String, String)> {
    let args = child_of_kind(call, "arguments")?;
    let mut cursor = args.walk();
    let mut children = args
        .named_children(&mut cursor)
        .filter(|arg| !arg.is_extra());
    let path = plain_string(children.next()?, source)?;
    let controller = module_alias(children.next()?, source)?;
    children.next().is_none().then_some((path, controller))
}

pub(super) fn verb_args(call: Node<'_>, source: &str) -> Option<(String, String, String)> {
    let args = child_of_kind(call, "arguments")?;
    let mut cursor = args.walk();
    let mut children = args
        .named_children(&mut cursor)
        .filter(|arg| !arg.is_extra());
    let path = plain_string(children.next()?, source)?;
    let controller = module_alias(children.next()?, source)?;
    let action = simple_atom(children.next()?, source)?;
    Some((path, controller, action))
}

fn plain_string(node: Node<'_>, source: &str) -> Option<String> {
    if node.kind() != "string"
        || node
            .child_by_field_name("quoted_start")
            .is_none_or(|start| node_text(start, source) != "\"")
    {
        return None;
    }
    let mut out = String::new();
    let mut cursor = node.walk();
    for child in node.named_children(&mut cursor) {
        if child.kind() != "quoted_content" {
            return None;
        }
        out.push_str(node_text(child, source));
    }
    (!out.is_empty()).then_some(out)
}

fn module_alias(node: Node<'_>, source: &str) -> Option<String> {
    if node.kind() != "alias" {
        return None;
    }
    let text = node_text(node, source);
    (!text.contains(char::is_whitespace)).then(|| text.to_string())
}

fn simple_atom(node: Node<'_>, source: &str) -> Option<String> {
    if node.kind() != "atom" {
        return None;
    }
    let name = node_text(node, source).trim_start_matches(':');
    let valid = name
        .bytes()
        .next()
        .is_some_and(|first| first.is_ascii_lowercase() || first == b'_')
        && name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_');
    valid.then(|| name.to_string())
}

fn node_text<'a>(node: Node<'_>, source: &'a str) -> &'a str {
    &source[node.byte_range()]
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
