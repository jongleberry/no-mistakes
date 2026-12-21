use super::commands::apply_command_property;
use super::exprs::resolve_binding;
use super::types::{clean_ident, type_tail, Binding, Scope, ScopeEntry, UsingScope};
use super::walk::Collector;
use crate::EmbeddedSqlReceiverEvidence;
use tree_sitter::Node;

pub(super) fn preserve_assignment_type(
    prior: Option<&ScopeEntry>,
    binding: Option<Binding>,
) -> Option<Binding> {
    let static_type = prior.and_then(|entry| entry.static_type.as_deref());
    match binding {
        Some(Binding::Unproven(mut evidence)) => {
            if prior_is_proven(prior) {
                return Some(Binding::UnknownPostgres);
            }
            if let Some(raw) = static_type {
                evidence.insert_type(&type_tail(raw));
            }
            Some(Binding::Unproven(evidence))
        }
        Some(binding) => Some(binding),
        None => {
            if prior_is_proven(prior) {
                return Some(Binding::UnknownPostgres);
            }
            let raw = static_type?;
            let mut retained = EmbeddedSqlReceiverEvidence::default();
            retained.insert_type(&type_tail(raw));
            Some(Binding::Unproven(retained))
        }
    }
}

fn prior_is_proven(prior: Option<&ScopeEntry>) -> bool {
    matches!(
        prior.map(|entry| &entry.binding),
        Some(binding) if !matches!(binding, Binding::Unproven(_))
    )
}

impl Collector<'_> {
    pub(super) fn apply_assignment(
        &mut self,
        left: Node<'_>,
        right: Node<'_>,
        simple: bool,
        usings: &UsingScope,
        scope: &mut Scope,
    ) {
        match left.kind() {
            "identifier" => self.apply_identifier_assignment(left, right, simple, usings, scope),
            "member_access_expression" => {
                self.apply_member_assignment(left, right, simple, usings, scope)
            }
            _ => {}
        }
    }

    fn apply_identifier_assignment(
        &mut self,
        left: Node<'_>,
        right: Node<'_>,
        simple: bool,
        usings: &UsingScope,
        scope: &mut Scope,
    ) {
        let name = clean_ident(self.state.source.get(left.byte_range()).unwrap_or_default());
        let prior = scope.get(name).cloned();
        let binding = if simple {
            resolve_binding(right, None, self.state.source, usings, scope)
        } else {
            None
        };
        let binding = preserve_assignment_type(prior.as_ref(), binding);
        let static_type = prior.and_then(|entry| entry.static_type);
        scope.remove(name);
        if let Some(binding) = binding {
            let stamp = self.next_stamp();
            scope.insert(
                name.to_owned(),
                ScopeEntry {
                    binding,
                    stamp,
                    static_type,
                },
            );
        }
    }

    fn apply_member_assignment(
        &mut self,
        left: Node<'_>,
        right: Node<'_>,
        simple: bool,
        usings: &UsingScope,
        scope: &mut Scope,
    ) {
        let Some(recv) = left.child_by_field_name("expression") else {
            return;
        };
        let Some(member) = left.child_by_field_name("name") else {
            return;
        };
        if recv.kind() != "identifier" {
            return;
        }
        let recv_name = clean_ident(self.state.source.get(recv.byte_range()).unwrap_or_default());
        let prop = clean_ident(
            self.state
                .source
                .get(member.byte_range())
                .unwrap_or_default(),
        );
        let Some(entry) = scope.get(recv_name).cloned() else {
            return;
        };
        let Binding::Command(mut state) = entry.binding else {
            return;
        };
        if simple {
            apply_command_property(&mut state, prop, right, self.state.source, usings, scope);
        } else if prop == "CommandText" {
            state.sql = None;
        }
        let stamp = self.next_stamp();
        // Update aliases together while keeping branch snapshots independent.
        for entry in scope.values_mut() {
            if let Binding::Command(other) = &mut entry.binding {
                if other.creation == state.creation {
                    other.clone_from(&state);
                    entry.stamp = stamp;
                }
            }
        }
    }
}
