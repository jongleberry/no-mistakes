use super::super::operands::descend;
use super::words::redirected;
use std::collections::BTreeSet;
use tree_sitter::Node;

/// The functions a script defines, to tell a function call from a command.
pub(super) struct Functions {
    /// Every name the script defines anywhere.
    declared: BTreeSet<String>,
    /// Definitions Bash always runs: `(name, end byte)`.
    certain: Vec<(String, usize)>,
    /// Where the first call outside every function body starts.
    first_call: usize,
    /// Names an enclosing script of the same shell already has.
    inherited: BTreeSet<String>,
}

impl Functions {
    pub(super) fn collect(root: Node<'_>, source: &str, inherited: BTreeSet<String>) -> Self {
        let text = |node: Node<'_>| source[node.byte_range()].to_string();
        let mut declared = inherited.clone();
        let mut removed = BTreeSet::new();
        let mut calls = Vec::new();
        let mut pending = vec![(root, false)];
        let mut cursor = root.walk();
        while let Some((node, in_body)) = pending.pop() {
            let definition = node.kind() == "function_definition";
            if let Some(name) = node.child_by_field_name("name") {
                if definition {
                    declared.insert(text(name));
                } else if node.kind() == "command" && !in_body {
                    calls.push((text(name), node.start_byte()));
                }
            }
            if node.kind() == "unset_command" {
                removed.extend(node.named_children(&mut cursor).map(text));
                removed.extend(redirected(node).into_iter().map(text));
            }
            let mut children = Vec::new();
            descend(node, &mut children);
            pending.extend(
                children
                    .into_iter()
                    .map(|child| (child, in_body || definition)),
            );
        }
        let certain = root
            .named_children(&mut cursor)
            .filter(|node| node.kind() == "function_definition")
            // `f() { ...; } &` defines `f` in a subshell only.
            .filter(|node| node.next_sibling().is_none_or(|next| next.kind() != "&"))
            .filter_map(|node| {
                let name = text(node.child_by_field_name("name")?);
                (!removed.contains(&name)).then_some((name, node.end_byte()))
            })
            .collect();
        let first_call = calls
            .iter()
            .filter(|(name, _)| declared.contains(name))
            .map(|(_, start)| *start)
            .min()
            .unwrap_or(usize::MAX);
        Self {
            declared,
            certain,
            first_call,
            inherited,
        }
    }

    pub(super) fn declares(&self, name: &str) -> bool {
        self.declared.contains(name)
    }

    /// Every name the script always defines at some point.
    pub(super) fn always(&self) -> BTreeSet<String> {
        let certain = self.certain.iter().map(|(name, _)| name.clone());
        self.inherited.iter().cloned().chain(certain).collect()
    }

    /// Every name Bash certainly has when `node` runs.
    pub(super) fn available_at(&self, node: Node<'_>) -> BTreeSet<String> {
        self.declared
            .iter()
            .filter(|name| self.defined_at(name, node))
            .cloned()
            .collect()
    }

    /// Whether Bash certainly has the function `name` when the command at
    /// `node` runs. A function body runs when it is called, so it also sees
    /// whatever is defined before the script calls its first function.
    pub(super) fn defined_at(&self, name: &str, node: Node<'_>) -> bool {
        if self.inherited.contains(name) {
            return true;
        }
        let mut parent = node.parent();
        let in_body = std::iter::from_fn(|| {
            let current = parent?;
            parent = current.parent();
            Some(current)
        })
        .any(|ancestor| ancestor.kind() == "function_definition");
        self.certain.iter().any(|(defined, end)| {
            defined == name && (*end <= node.start_byte() || (in_body && *end <= self.first_call))
        })
    }
}
