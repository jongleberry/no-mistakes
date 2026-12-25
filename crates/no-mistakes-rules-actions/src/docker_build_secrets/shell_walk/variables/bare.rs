//! `--build-arg NAME` without a value: docker reads `NAME` from the environment
//! of the command.

use super::ShellVariables;
use crate::launchers::wrappers::EnvEffect;
use tree_sitter::Node;

impl ShellVariables<'_, '_> {
    /// Whether that environment holds a secret under `name`: from a prefix
    /// assignment, from `env:`, from an exported assignment, or from a wrapper
    /// such as `env`/`sudo`/`exec`.
    pub(in crate::docker_build_secrets) fn forwards(&self, name: &str) -> bool {
        let assigned = self.assigned();
        let prefix = self
            .command
            .named_children(&mut self.command.walk())
            .filter(|child| child.kind() == "variable_assignment" && self.names(*child, name))
            .last();
        let mut holds = if let Some(prefix) = prefix {
            prefix
                .child_by_field_name("value")
                .is_some_and(|value| self.carries_secret(value, &assigned))
        } else {
            self.holds(name, &assigned)
                && (self.env.sets(name)
                    || self.env.holds_secret(name, self.options)
                    || self.exported(name))
        };
        for effect in self.env_effects {
            match effect {
                EnvEffect::Clear => holds = false,
                EnvEffect::Unset(unset) if unset == name => holds = false,
                EnvEffect::Set {
                    name: set,
                    word_index,
                } if set == name => {
                    holds = word_index
                        .and_then(|i| self.command_nodes.get(i))
                        .is_some_and(|&node| self.carries_secret(node, &assigned));
                }
                _ => {}
            }
        }
        holds
    }

    fn names(&self, assignment: Node<'_>, name: &str) -> bool {
        assignment
            .child_by_field_name("name")
            .is_some_and(|node| &self.script[node.byte_range()] == name)
    }

    /// An `export` (or `declare -x`) of `name` comes before the command.
    fn exported(&self, name: &str) -> bool {
        let mut stack = vec![self.command];
        while let Some(parent) = stack.last().and_then(Node::parent) {
            stack = vec![parent];
        }
        while let Some(node) = stack.pop() {
            if node.start_byte() >= self.command.start_byte() {
                continue;
            }
            let text = &self.script[node.byte_range()];
            if node.kind() == "declaration_command"
                && (text.starts_with("export") || text.starts_with("declare -x"))
                && super::scope::visible(node, self.command)
                && node.named_children(&mut node.walk()).any(|child| {
                    self.names(child, name) || &self.script[child.byte_range()] == name
                })
            {
                return true;
            }
            stack.extend(node.children(&mut node.walk()));
        }
        false
    }
}
