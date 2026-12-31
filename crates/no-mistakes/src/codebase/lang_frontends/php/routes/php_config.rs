use super::{add, children, controller_resource, literal, yaml, Load, Node, Path, Value};
// Routes::config accepts the same import maps as YAML. Keep computed
// values present as null so a dynamic prefix cannot become an absent one.
fn config_value(node: Node<'_>, source: &str) -> Value {
    if node.kind() != "array_creation_expression" {
        return literal(node, source).map_or(Value::Null, |s| Value::String(s.into()));
    }
    let mut fields = serde_yaml::Mapping::new();
    for pair in children(node) {
        let mut parts = children(pair);
        if let (Some(key), Some(value)) = (parts.next(), parts.next()) {
            if let Some(key) = literal(key, source) {
                fields.insert(Value::String(key.into()), config_value(value, source));
            }
        }
    }
    Value::Mapping(fields)
}

pub(super) fn php(node: Node<'_>, source: &str, root: &Path, dir: &Path, loads: &mut Vec<Load>) {
    let name = |n: Node<'_>| {
        n.child_by_field_name("name")
            .map(|s| &source[s.byte_range()])
    };
    let arg = |n: Node<'_>, i| {
        let args = n.child_by_field_name("arguments")?;
        literal(children(children(args).nth(i)?).last()?, source)
    };
    if node.kind() == "scoped_call_expression"
        && name(node) == Some("config")
        && node
            .child_by_field_name("scope")
            .is_some_and(|n| source[n.byte_range()].rsplit('\\').next() == Some("Routes"))
    {
        let line = node.start_position().row + 1;
        if let Some(array) = node
            .child_by_field_name("arguments")
            .and_then(|n| children(n).next())
            .and_then(|n| children(n).last())
            .filter(|n| n.kind() == "array_creation_expression")
        {
            let before = loads.len();
            yaml(&config_value(array, source), root, dir, loads);
            for load in &mut loads[before..] {
                load.line = line;
            }
        } else {
            add(root, dir, None, None, false, line, loads);
        }
        return;
    }
    if node.kind() == "member_call_expression" && name(node) == Some("import") {
        let resource = arg(node, 0);
        let kind = arg(node, 1);
        let computed_untyped = resource.is_none()
            && node.child_by_field_name("arguments").is_some_and(|args| {
                children(args)
                    .filter(|arg| arg.kind() == "argument")
                    .nth(1)
                    .is_none_or(|arg| {
                        children(arg)
                            .last()
                            .is_some_and(|value| value.kind() == "null")
                    })
            });
        if computed_untyped || controller_resource(resource, kind) {
            let mut prefix = Some("");
            let mut excluded = false;
            let mut parent = node.parent();
            while let Some(call) = parent.filter(|p| p.kind() == "member_call_expression") {
                match name(call) {
                    Some("prefix") => prefix = arg(call, 0),
                    Some("exclude") => excluded = true,
                    _ => {}
                }
                parent = call.parent();
            }
            if !computed_untyped || prefix != Some("") {
                add(
                    root,
                    dir,
                    resource,
                    prefix,
                    excluded,
                    node.start_position().row + 1,
                    loads,
                );
            }
        }
    }
    for child in children(node) {
        php(child, source, root, dir, loads);
    }
}
