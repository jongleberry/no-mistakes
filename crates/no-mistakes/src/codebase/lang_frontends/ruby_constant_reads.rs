use super::Ancestor;
use std::collections::{BTreeMap, BTreeSet};

type Scope = (Vec<String>, bool);

#[derive(Default)]
pub(in super::super) struct Reads {
    pub(in super::super) names: BTreeMap<String, BTreeSet<Scope>>,
    pub(super) parents: Vec<(String, Vec<String>, Ancestor)>,
}

impl Reads {
    pub(in super::super) fn record(&mut self, source: &str, node: tree_sitter::Node<'_>) {
        if let Some(name) = static_const(source, node) {
            let mut lexical = nesting(source, node);
            let receiver = name.starts_with("self::");
            if receiver {
                // self:: starts at the current namespace, without a lexical
                // search through enclosing modules or a top-level fallback.
                if !class_receiver(node) {
                    return;
                }
                lexical = lexical.pop().into_iter().collect();
            }
            self.names
                .entry(name.trim_start_matches("self::").to_owned())
                .or_default()
                .insert((lexical, receiver));
        }
        match node.kind() {
            "class" => {
                if let Some((owner, choices)) = superclass(source, node) {
                    self.parents.push((owner, choices, Ancestor::Superclass));
                }
            }
            "call" => self.mixins(source, node),
            _ => {}
        }
    }

    // An include or prepend on self in the class/module body
    // changes that namespace's ancestor list.
    fn mixins(&mut self, source: &str, node: tree_sitter::Node<'_>) {
        let Some(method) = node.child_by_field_name("method") else {
            return;
        };
        let kind = match &source[method.byte_range()] {
            "include" => Ancestor::Included,
            "prepend" => Ancestor::Prepended,
            _ => return,
        };
        if node
            .child_by_field_name("receiver")
            .is_some_and(|receiver| receiver.kind() != "self")
            || !node
                .parent()
                .and_then(|body| body.parent())
                .is_some_and(|owner| matches!(owner.kind(), "class" | "module"))
        {
            return;
        }
        let Some(args) = node.child_by_field_name("arguments") else {
            return;
        };
        let scope = nesting(source, node);
        let Some(owner) = scope.last() else {
            return;
        };
        // Ruby adds the last argument first, so the first has precedence.
        let mut cursor = args.walk();
        let start = self.parents.len();
        for name in args
            .named_children(&mut cursor)
            .filter_map(|arg| constant_name(source, arg))
        {
            self.parents
                .push((owner.clone(), candidates(&scope, &name).collect(), kind));
        }
        self.parents[start..].reverse();
    }
}

// Collect literal inheritance during the same parse so a reopened class can
// use its superclass even when the header lives in another file.
fn superclass(source: &str, node: tree_sitter::Node<'_>) -> Option<(String, Vec<String>)> {
    let raw = constant_name(source, node.child_by_field_name("name")?)?;
    let parent = node.child_by_field_name("superclass")?.named_child(0)?;
    let name = constant_name(source, parent)?;
    let scope = nesting(source, node);
    let class = candidates(&scope, &raw).next()?;
    Some((class, candidates(&scope, &name).collect()))
}

fn candidates<'a>(scope: &'a [String], name: &'a str) -> impl Iterator<Item = String> + 'a {
    let key = name.trim_start_matches("::");
    scope
        .iter()
        .rev()
        .filter(move |_| !name.starts_with("::"))
        .map(move |prefix| format!("{prefix}::{key}"))
        .chain(std::iter::once(key.to_owned()))
}

// Ruby searches the enclosing modules, nearest first, then the top level.
// A compact "class A::B" adds A::B to that search, without adding A.
fn nesting(source: &str, mut node: tree_sitter::Node<'_>) -> Vec<String> {
    let text = &source[node.byte_range()];
    let mut scope = Vec::new();
    if text.starts_with("::") {
        return Vec::new();
    }
    while let Some(parent) = node.parent() {
        if matches!(parent.kind(), "module" | "class")
            && parent.child_by_field_name("body") == Some(node)
        {
            if let Some(name) = parent.child_by_field_name("name") {
                if let Some(part) = constant_name(source, name) {
                    scope.push(part);
                }
            }
        }
        node = parent;
    }
    let mut names = Vec::new();
    let mut prefix = String::new();
    for name in scope.into_iter().rev() {
        if name.starts_with("::") {
            prefix.clear();
        }
        prefix.push_str(name.trim_start_matches("::"));
        names.push(prefix.clone());
        prefix.push_str("::");
    }
    names
}

// Only a constant read is a dependency. In particular the nested class in
// "module Admin; class Price; end; end" does not read the top-level Price.
fn static_const(source: &str, node: tree_sitter::Node<'_>) -> Option<String> {
    if !matches!(node.kind(), "constant" | "scope_resolution") {
        return None;
    }
    let parent = node.parent()?;
    let is_field = |field| parent.child_by_field_name(field) == Some(node);
    match parent.kind() {
        "scope_resolution" => return None,
        "class" | "module" if is_field("name") && node.kind() == "constant" => return None,
        "method" | "singleton_method" if is_field("name") => return None,
        "assignment" if is_field("left") => return None,
        "call" if is_field("method") => return None,
        _ => {}
    }
    if source[node.end_byte()..]
        .trim_start()
        .starts_with(".constantize")
    {
        return None;
    }
    constant_name(source, node).map(|name| name.trim_start_matches("::").to_owned())
}

// A scope resolution can span whitespace, comments, and line breaks.
// Gather only constant fields and preserve an explicit top-level prefix.
fn constant_name(source: &str, mut node: tree_sitter::Node<'_>) -> Option<String> {
    let mut parts = Vec::new();
    while node.kind() == "scope_resolution" {
        let name = node.child_by_field_name("name")?;
        parts.push(&source[name.byte_range()]);
        let Some(scope) = node.child_by_field_name("scope") else {
            parts.push("");
            break;
        };
        node = scope;
    }
    if node.kind() == "constant" || (node.kind() == "self" && !parts.is_empty()) {
        parts.push(&source[node.byte_range()]);
    } else if node.kind() != "scope_resolution" {
        return None;
    }
    parts.reverse();
    Some(parts.join("::"))
}

// In an instance method self is an object, not the surrounding class.
fn class_receiver(mut node: tree_sitter::Node<'_>) -> bool {
    while let Some(parent) = node.parent() {
        match parent.kind() {
            "class" | "module" => return true,
            "method" | "singleton_method" | "singleton_class" => return false,
            _ => node = parent,
        }
    }
    false
}
