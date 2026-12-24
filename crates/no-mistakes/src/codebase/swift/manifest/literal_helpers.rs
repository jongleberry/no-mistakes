use super::constants::read_declaration;
use super::helpers::Helpers;
use super::written::{is_list, is_target};
use std::collections::HashMap;
use tree_sitter::Node;

/// Calls that neither return targets nor add one.
const HARMLESS_CALLS: [&str; 5] = [
    "assert",
    "fatalError",
    "precondition",
    "preconditionFailure",
    "print",
];

/// Helpers whose targets are all literals. The manifest reader finds these where
/// they are written, so a call that is not written out loses nothing.
pub(super) struct LiteralHelpers<'a, 't> {
    source: &'t str,
    helpers: &'a Helpers<'t>,
    known: HashMap<&'t str, bool>,
}

impl<'a, 't> LiteralHelpers<'a, 't> {
    pub(super) fn new(helpers: &'a Helpers<'t>, source: &'t str) -> Self {
        Self {
            source,
            helpers,
            known: HashMap::new(),
        }
    }

    /// Every declaration counts: `#if` branches can declare a name twice.
    pub(super) fn contains(&mut self, name: &str) -> bool {
        if let Some(is_literal) = self.known.get(name) {
            return *is_literal;
        }
        let helpers = self.helpers;
        let mut declarations = helpers
            .declarations
            .iter()
            .filter(|(known, _)| *known == name);
        let Some((name, first)) = declarations.next() else {
            return false;
        };
        // The answer for a helper that calls itself.
        self.known.insert(name, false);
        let is_literal =
            self.is_literal(*first) && declarations.all(|(_, node)| self.is_literal(*node));
        self.known.insert(name, is_literal);
        is_literal
    }

    fn is_literal(&mut self, declaration: Node<'t>) -> bool {
        let mut body = Body {
            source: self.source,
            helpers: self,
            lists: HashMap::new(),
        };
        let statements = declaration
            .child_by_field_name("body")
            .filter(|_| !no_mistakes_rule_kernel::syntax::has_syntax_error(declaration))
            .and_then(|body| children(body).next());
        statements.is_some_and(|block| block.kind() == "statements" && body.reads_block(block))
    }
}

/// One function body. A statement it does not know makes the helper unread.
struct Body<'b, 'a, 't> {
    source: &'t str,
    helpers: &'b mut LiteralHelpers<'a, 't>,
    /// Whether each local name holds only literal targets.
    lists: HashMap<&'t str, bool>,
}

impl<'t> Body<'_, '_, 't> {
    fn text(&self, node: Node<'t>) -> &'t str {
        &self.source[node.byte_range()]
    }

    fn reads_block(&mut self, block: Node<'t>) -> bool {
        children(block).all(|statement| self.reads(statement))
    }

    fn reads(&mut self, statement: Node<'t>) -> bool {
        match statement.kind() {
            "property_declaration" => self.reads_declaration(statement),
            "assignment" => self.reads_assignment(statement),
            "if_statement" | "guard_statement" | "switch_statement" | "switch_entry" => {
                children(statement).all(|child| match child.kind() {
                    "statements" => self.reads_block(child),
                    "if_statement" | "switch_entry" => self.reads(child),
                    _ => !self.uses_list(child),
                })
            }
            "control_transfer_statement" => match statement.child_by_field_name("result") {
                Some(result) => self.is_list(result),
                None => !self.text(statement).starts_with("return"),
            },
            "call_expression" => self.reads_call(statement),
            _ => self.is_list(statement),
        }
    }

    fn reads_declaration(&mut self, statement: Node<'t>) -> bool {
        // A computed or observed variable has a block of code as another child.
        let is_plain = |child: Node<'_>| {
            ["value_binding_pattern", "pattern", "type_annotation"].contains(&child.kind())
        };
        let bindings = read_declaration(statement, self.source).map(|found| found.bindings);
        let bindings = bindings.unwrap_or_default();
        let is_value = |child: Node<'_>| bindings.iter().any(|(_, value)| *value == Some(child));
        if !children(statement).all(|child| is_plain(child) || is_value(child)) {
            return false;
        }
        bindings.into_iter().all(|(name, value)| {
            let is_literal = value.is_none_or(|value| self.is_list(value));
            if !is_literal && value.is_some_and(|value| self.uses_list(value)) {
                return false;
            }
            let known = self.lists.entry(&self.source[name.byte_range()]);
            known
                .and_modify(|known| *known &= is_literal)
                .or_insert(is_literal);
            true
        })
    }

    /// `targets = [...]` and `targets += [...]`.
    fn reads_assignment(&mut self, statement: Node<'t>) -> bool {
        let part = |field| statement.child_by_field_name(field);
        let (Some(target), Some(value)) = (part("target"), part("result")) else {
            return false;
        };
        match self.lists.get(self.text(target)) {
            Some(true) => self.is_list(value),
            Some(false) => !self.uses_list(value),
            None => false,
        }
    }

    /// `targets.append(...)`, a harmless call, or a call that returns targets.
    fn reads_call(&mut self, call: Node<'t>) -> bool {
        let callee = call.named_child(0).map_or("", |callee| self.text(callee));
        if HARMLESS_CALLS.contains(&callee) {
            return true;
        }
        let list = callee
            .strip_suffix(".append")
            .and_then(|name| self.lists.get(name));
        if list != Some(&true) {
            return self.is_list(call);
        }
        let suffix = call
            .named_child(1)
            .filter(|suffix| suffix.named_child_count() == 1);
        let arguments = suffix.and_then(|suffix| suffix.named_child(0));
        arguments.is_some_and(|arguments| {
            arguments.kind() == "value_arguments"
                && children(arguments).all(|argument| {
                    let value = argument.child_by_field_name("value");
                    value.is_some_and(|value| self.is_list(value))
                })
        })
    }

    fn is_list(&mut self, node: Node<'t>) -> bool {
        is_list(node, &mut |callee, call| {
            let name = self.text(callee);
            match callee.kind() {
                "simple_identifier" if callee == call => self.lists.get(name) == Some(&true),
                "simple_identifier" => self.helpers.contains(name),
                "array_literal" => self.text(call) == "[Target]()",
                _ => is_target(callee, call, self.source),
            }
        })
    }

    /// Any use of a list outside the known forms can change it.
    fn uses_list(&self, node: Node<'t>) -> bool {
        let is_list = |node| self.lists.get(self.text(node)) == Some(&true);
        (node.kind() == "simple_identifier" && is_list(node))
            || children(node).any(|child| self.uses_list(child))
    }
}

/// Named children without comments and `#if` lines.
fn children(node: Node<'_>) -> impl Iterator<Item = Node<'_>> {
    let children = (0..node.named_child_count()).filter_map(move |at| node.named_child(at as u32));
    children.filter(|child| !child.is_extra() && child.kind() != "directive")
}
