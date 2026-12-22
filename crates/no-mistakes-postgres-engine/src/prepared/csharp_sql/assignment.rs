use super::super::assignment_type::{preserve_assignment_type, AssignmentBinding};
use super::commands::apply_command_property;
use super::exprs::resolve_binding;
use super::types::{
    annotation_binding, clean_ident, type_tail, Binding, Scope, ScopeEntry, UsingScope,
};
use super::walk::Collector;
use crate::EmbeddedSqlReceiverEvidence;
use tree_sitter::Node;

impl AssignmentBinding<UsingScope> for Binding {
    fn annotation(raw: &str, usings: &UsingScope) -> Option<Self> {
        annotation_binding(raw, usings)
    }

    fn has_exact_driver_type(&self) -> bool {
        matches!(
            self,
            Binding::Connection | Binding::DataSource | Binding::Transaction | Binding::Command(_)
        )
    }

    fn unknown_postgres() -> Self {
        Binding::UnknownPostgres
    }

    fn into_unproven(self) -> Result<EmbeddedSqlReceiverEvidence, Self> {
        match self {
            Binding::Unproven(evidence) => Ok(evidence),
            binding => Err(binding),
        }
    }

    fn from_unproven(evidence: EmbeddedSqlReceiverEvidence) -> Self {
        Binding::Unproven(evidence)
    }

    fn type_tail(raw: &str) -> String {
        type_tail(raw)
    }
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
                self.apply_member_assignment(left, right, simple, usings, scope);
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
        let binding = preserve_assignment_type(
            prior.as_ref().map(|entry| &entry.binding),
            prior
                .as_ref()
                .and_then(|entry| entry.static_type.as_deref()),
            binding,
            usings,
        );
        let static_type = prior.and_then(|entry| entry.static_type);
        let binding = binding.or_else(|| static_type.as_ref().map(|_| Binding::Declared));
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
            state.sql = vec![None];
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
