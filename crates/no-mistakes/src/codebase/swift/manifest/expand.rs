use super::constants::{static_text, top_level_constants, Constants};
use super::edits::{apply, Edit};
use super::gaps::{find_gaps, ManifestGap};
use super::helpers::{Argument, Helpers};
use super::names::{helper_callee, is_complete, is_operation, is_value_name};
use super::parser::target_calls;
use crate::codebase::swift::source::parse_tree;
use std::borrow::Cow;
use std::collections::{HashMap, HashSet};
use tree_sitter::{Node, Tree};

/// Limits on nested and on all helper calls, for helpers that call themselves.
const MAX_DEPTH: usize = 8;
const MAX_CALLS: usize = 1000;

pub(crate) struct ExpandedManifest<'a> {
    pub(crate) text: Cow<'a, str>,
    /// The syntax tree of `text`.
    pub(crate) tree: Tree,
    /// Places in the original source that can add targets, dependencies or local
    /// packages the text does not show.
    pub(crate) gaps: Vec<ManifestGap>,
}

/// Writes out the string arguments and list items of a manifest that are built
/// from top-level string constants (`name: login`, `"\(login)Tests"`), and the
/// targets of each call to a helper function (`feature("Login")`), so the
/// manifest reader sees literals. The declarations of the helpers whose calls
/// are written out are removed. Everything else keeps its text, including the
/// `path:` of a top-level target, for which the reader has its own fallback.
pub(crate) fn expand_manifest(source: &str) -> ExpandedManifest<'_> {
    let tree = parse_tree(source);
    let root = tree.root_node();
    let helpers = Helpers::read(root, source);
    let mut expander = Expander {
        source,
        helpers: &helpers,
        globals: top_level_constants(root, source),
        calls: 0,
        used: HashSet::new(),
    };
    let mut edits = Vec::new();
    expander.collect(root, &expander.top_level(0), &mut edits);
    // The calls now hold the targets of these functions.
    let declarations = helpers.declarations.iter();
    let used = declarations.filter(|(name, _)| expander.used.contains(name));
    edits.extend(used.map(|(_, declaration)| Edit {
        range: declaration.byte_range(),
        text: String::new(),
        is_call: false,
    }));
    edits.sort_by_key(|edit| edit.range.start);
    let written = (!edits.is_empty()).then(|| apply(source, 0..source.len(), &edits));
    let text = written.map_or(Cow::Borrowed(source), Cow::Owned);
    let written = match &text {
        Cow::Borrowed(_) => None,
        Cow::Owned(text) => Some(parse_tree(text)),
    };
    let of_text = written.as_ref().unwrap_or(&tree);
    let gaps = find_gaps(root, source, &helpers, &edits, &text, of_text);
    let tree = written.unwrap_or(tree);
    ExpandedManifest { text, tree, gaps }
}

/// Names a piece of source can use, at a depth of helper calls.
#[derive(Clone)]
struct Scope {
    constants: Constants,
    /// Parameters and local names whose value is not one fixed string.
    expressions: HashMap<String, String>,
    depth: usize,
}

struct Expander<'a, 't> {
    source: &'t str,
    helpers: &'a Helpers<'t>,
    globals: Constants,
    calls: usize,
    used: HashSet<&'t str>,
}

impl<'t> Expander<'_, 't> {
    fn top_level(&self, depth: usize) -> Scope {
        Scope {
            constants: self.globals.clone(),
            expressions: HashMap::new(),
            depth,
        }
    }

    fn collect(&mut self, node: Node<'t>, scope: &Scope, edits: &mut Vec<Edit>) {
        // Parameters and local names can hide a constant inside a block or a type.
        if matches!(
            node.kind(),
            "statements" | "class_declaration" | "function_declaration"
        ) {
            return;
        }
        let source = self.source;
        let mut edit = |range, text, is_call| {
            edits.push(Edit {
                range,
                text,
                is_call,
            });
        };
        if is_complete(node, source, scope.depth > 0) {
            if let Some(text) = static_text(node, source, &scope.constants) {
                let literal = format!("\"{text}\"");
                if literal != source[node.byte_range()] {
                    edit(node.byte_range(), literal, false);
                }
                return;
            }
        }
        if node.kind() == "simple_identifier" && is_value_name(node) {
            if let Some(text) = scope.expressions.get(&source[node.byte_range()]) {
                edit(node.byte_range(), text.clone(), false);
            }
            return;
        }
        if let Some(callee) = helper_callee(node, source, self.helpers) {
            if let Some(text) = self.inline(callee, node, scope) {
                edit(callee.start_byte()..node.end_byte(), text, true);
                // `[...] + feature("Login")` parses as a call of the whole sum.
                if let Some(head) = node.named_child(0).filter(|head| *head != callee) {
                    self.collect(head, scope, edits);
                }
                return;
            }
        }
        let mut cursor = node.walk();
        for child in node.named_children(&mut cursor) {
            self.collect(child, scope, edits);
        }
    }

    /// The result of a helper with the arguments of this call in place.
    fn inline(&mut self, callee: Node<'t>, call: Node<'t>, scope: &Scope) -> Option<String> {
        let name = &self.source[callee.byte_range()];
        let helper = self.helpers.get(name)?;
        let arguments = helper.arguments(call, self.source)?;
        if scope.depth == MAX_DEPTH || self.calls == MAX_CALLS {
            return None;
        }
        self.calls += 1;
        let used = self.used.clone();
        let mut inner = self.top_level(scope.depth + 1);
        for (parameter, argument) in helper.parameters.iter().zip(arguments) {
            match argument {
                Argument::Passed(value) => self.bind(parameter.name, value, scope, &mut inner),
                Argument::Default(value) => {
                    let globals = self.top_level(scope.depth);
                    self.bind(parameter.name, value, &globals, &mut inner);
                }
            }
        }
        for (name, value) in &helper.locals {
            let known = inner.clone();
            self.bind(name, *value, &known, &mut inner);
        }
        let text = self.render(helper.result, &inner);
        // Names inside a block (`if isCI { return all }`) keep their text, so the
        // targets they stand for would be nowhere.
        let is_lost =
            |value: &String| !text.contains(value.as_str()) && !target_calls(value).is_empty();
        if inner.expressions.values().any(is_lost) {
            self.used = used;
            return None;
        }
        self.used.insert(name);
        Some(text)
    }

    fn bind(&mut self, name: &str, value: Node<'t>, from: &Scope, into: &mut Scope) {
        let text = static_text(value, self.source, &from.constants);
        into.expressions.remove(name);
        if text.is_none() {
            into.expressions
                .insert(name.to_string(), self.render(value, from));
        }
        into.constants.insert(name.to_string(), text);
    }

    /// The text that takes the place of a name or a call. Without parentheses,
    /// `["Core"] + extra` with `a ? b : c` as `extra` would lose `Core`.
    fn render(&mut self, value: Node<'t>, scope: &Scope) -> String {
        let mut edits = Vec::new();
        self.collect(value, scope, &mut edits);
        edits.sort_by_key(|edit| edit.range.start);
        let text = apply(self.source, value.byte_range(), &edits);
        if is_operation(value) {
            return format!("({text})");
        }
        text
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod tests;
