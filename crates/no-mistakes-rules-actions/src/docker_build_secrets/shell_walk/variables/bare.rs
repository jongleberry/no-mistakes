//! `--build-arg NAME` without a value: docker reads `NAME` from the environment
//! of the command.

use super::super::super::flag_value::is_test_value;
use super::super::super::shell_args::unquote;
use super::{is_literal, ShellVariables};
use crate::launchers::wrappers::EnvEffect;
use std::collections::BTreeMap;
use tree_sitter::Node;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::docker_build_secrets) enum ForwardState {
    No,
    Yes,
    Uncertain,
}

impl ShellVariables<'_, '_> {
    /// Whether that environment holds a secret under `name`: from a prefix
    /// assignment, from `env:`, from an exported assignment, or from a wrapper
    /// such as `env`/`sudo`/`exec`.
    pub(in crate::docker_build_secrets) fn forwards(&self, name: &str) -> ForwardState {
        let assigned = self.assigned();
        let prefix = self
            .command
            .named_children(&mut self.command.walk())
            .filter(|child| child.kind() == "variable_assignment" && self.names(*child, name))
            .last();
        let holds = if let Some(prefix) = prefix {
            prefix
                .child_by_field_name("value")
                .is_some_and(|value| self.value_holds_secret(name, value, &assigned))
        } else {
            self.holds(name, &assigned)
                && (self.env.sets(name)
                    || self.env.holds_secret(name, self.options)
                    || self.exported(name))
        };
        let mut state = if holds {
            ForwardState::Yes
        } else {
            ForwardState::No
        };
        for effect in self.env_effects {
            match effect {
                EnvEffect::Clear => state = ForwardState::No,
                EnvEffect::Unset(unset) if unset == name => state = ForwardState::No,
                EnvEffect::Unknown => {
                    if state == ForwardState::Yes {
                        state = ForwardState::Uncertain;
                    }
                }
                EnvEffect::Set {
                    name: set,
                    word_index,
                } if set == name => {
                    let sets_secret = word_index
                        .and_then(|i| self.command_nodes.get(i))
                        .is_some_and(|&node| self.wrapper_set_holds_secret(name, node, &assigned));
                    state = if sets_secret {
                        ForwardState::Yes
                    } else {
                        ForwardState::No
                    };
                }
                _ => {}
            }
        }
        state
    }

    fn wrapper_set_holds_secret(
        &self,
        name: &str,
        node: Node<'_>,
        assigned: &BTreeMap<&str, bool>,
    ) -> bool {
        let text = &self.script[node.byte_range()];
        let raw_val = text.split_once('=').map_or("", |(_, value)| value);
        self.carries_secret(node, assigned)
            || (self.options.matches_secret_name(name)
                && !is_literal(node, raw_val)
                && !is_test_value(unquote(raw_val)))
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
