use super::{child_of_kind, Node};
use crate::fx::FxHashMap;

// A binding is visible after the directive until the containing block ends.
// Keep a stack per name so a nested alias does not leak into the next test.
pub(super) type Prefixes = FxHashMap<String, Vec<(usize, String)>>;

fn bind(path: String, renamed: Option<&str>, end: usize, prefixes: &mut Prefixes) {
    let short = renamed.unwrap_or_else(|| path.rsplit('.').next().unwrap_or(&path));
    let short = short.strip_prefix("Elixir.").unwrap_or(short);
    prefixes
        .entry(short.to_owned())
        .or_default()
        .push((end, path));
}

fn bind_group(group: Node<'_>, source: &str, end: usize, prefixes: &mut Prefixes) {
    let (Some(base), Some(members)) = (
        group.child_by_field_name("left"),
        group.child_by_field_name("right"),
    ) else {
        return;
    };
    if base.kind() != "alias" || members.kind() != "tuple" || group.has_error() {
        return;
    }
    // Evaluate the base once, before a group member can shadow it.
    let base = expand(&source[base.byte_range()], base.start_byte(), prefixes);
    for member in members.named_children(&mut members.walk()) {
        if member.kind() == "alias" {
            let suffix: String = source[member.byte_range()].split_whitespace().collect();
            bind(format!("{base}.{suffix}"), None, end, prefixes);
        }
    }
}

pub(super) fn directive(
    call: Node<'_>,
    source: &str,
    end: usize,
    prefixes: &mut Prefixes,
    names: &mut Vec<String>,
) {
    let require = super::call_target_name(call, source) == Some("require");
    let Some(args) = child_of_kind(call, "arguments") else {
        return;
    };
    if let Some(group) = child_of_kind(args, "dot") {
        if !require {
            bind_group(group, source, end, prefixes);
        }
        return;
    }
    let Some(module) = child_of_kind(args, "alias") else {
        return;
    };
    let path = expand(&source[module.byte_range()], module.start_byte(), prefixes);
    let options = child_of_kind(args, "list").unwrap_or(args);
    let renamed = child_of_kind(options, "keywords").and_then(|keywords| {
        let mut cursor = keywords.walk();
        let mut pairs = keywords.named_children(&mut cursor);
        pairs.find_map(|pair| {
            let key = pair.child_by_field_name("key")?;
            let value = pair.child_by_field_name("value")?;
            (source[key.byte_range()].trim() == "as:" && value.kind() == "alias").then(|| {
                source[value.byte_range()]
                    .split_whitespace()
                    .collect::<String>()
            })
        })
    });
    // A require is a module use. Only its explicit as: option installs
    // an alias, unlike an ordinary alias directive.
    if require {
        names.push(path.clone());
        if renamed.is_none() {
            return;
        }
    }
    bind(path, renamed.as_deref(), end, prefixes);
}

pub(super) fn expand(name: &str, position: usize, prefixes: &mut Prefixes) -> String {
    let name: String = name.split_whitespace().collect();
    // An explicit Elixir root bypasses any local alias for the first segment.
    if let Some(absolute) = name.strip_prefix("Elixir.") {
        return absolute.to_owned();
    }
    let head = name.split('.').next().unwrap_or(&name);
    if let Some(bindings) = prefixes.get_mut(head) {
        while bindings.last().is_some_and(|(end, _)| *end <= position) {
            bindings.pop();
        }
        if let Some((_, path)) = bindings.last() {
            return format!("{path}{}", &name[head.len()..]);
        }
    }
    name
}
