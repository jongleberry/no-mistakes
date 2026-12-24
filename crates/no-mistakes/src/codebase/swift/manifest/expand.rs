use super::constants::{static_text, top_level_constants, Constants};
use super::gaps::{find_gaps, ManifestGap};
use super::helpers::{Argument, Helpers};
use super::names::{helper_callee, is_complete, is_value_name};
use crate::codebase::swift::source::parse_tree;
use std::borrow::Cow;
use std::collections::{HashMap, HashSet};
use std::ops::Range;
use tree_sitter::{Node, Tree};

/// Helpers that call helpers, and calls in all, before the rest stays unread.
/// Both stop helpers that call themselves or multiply each other.
const MAX_DEPTH: usize = 8;
const MAX_CALLS: usize = 1000;

pub(crate) struct ExpandedManifest<'a> {
    pub(crate) text: Cow<'a, str>,
    /// The syntax tree of `text`.
    pub(crate) tree: Tree,
    /// Places in the original source that can add targets the text does not show.
    pub(crate) gaps: Vec<ManifestGap>,
}

pub(super) struct Edit {
    pub(super) range: Range<usize>,
    pub(super) text: String,
    /// The text holds the targets of a helper call.
    pub(super) is_call: bool,
}

/// Writes out the string arguments and list items of a manifest that are built
/// from top-level string constants (`name: login`, `"\(login)Tests"`), and the
/// targets of each call to a helper function (`feature("Login")`), so the
/// manifest reader sees literals. Everything else keeps its text, including a
/// top-level `path:`, for which the reader has its own fallback.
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
    let gaps = find_gaps(root, source, &helpers, &edits, &text);
    let tree = match &text {
        Cow::Borrowed(_) => tree,
        Cow::Owned(text) => parse_tree(text),
    };
    ExpandedManifest { text, tree, gaps }
}

fn apply(source: &str, range: Range<usize>, edits: &[Edit]) -> String {
    let mut text = String::new();
    let mut position = range.start;
    for edit in edits {
        text.push_str(&source[position..edit.range.start]);
        text.push_str(&edit.text);
        position = edit.range.end;
    }
    text.push_str(&source[position..range.end]);
    text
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
        self.used.insert(name);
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
        Some(self.render(helper.result, &inner))
    }

    fn bind(&mut self, name: &str, value: Node<'t>, from: &Scope, into: &mut Scope) {
        let text = static_text(value, self.source, &from.constants);
        into.expressions.remove(name);
        if text.is_none() {
            let expression = self.render(value, from);
            into.expressions.insert(name.to_string(), expression);
        }
        into.constants.insert(name.to_string(), text);
    }

    fn render(&mut self, node: Node<'t>, scope: &Scope) -> String {
        let mut edits = Vec::new();
        self.collect(node, scope, &mut edits);
        edits.sort_by_key(|edit| edit.range.start);
        apply(self.source, node.byte_range(), &edits)
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod tests;
