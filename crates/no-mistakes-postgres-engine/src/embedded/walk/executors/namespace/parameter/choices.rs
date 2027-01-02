use super::super::{Choice, MemberCall, ScopeVisitor};
use super::{Context, UnprovenMemberQuery};
use crate::fx::FxHashMap;

#[derive(Default)]
pub(in crate::embedded::walk::executors::namespace) struct Reads {
    pub(super) lookups: FxHashMap<u32, Lookup>,
    pub(super) local: Vec<Local>,
}

pub(super) struct Local {
    pub(super) choice: Choice,
    pub(super) span: (u32, u32),
    pub(super) site: Option<UnprovenMemberQuery>,
}

pub(super) struct Lookup {
    pub(super) start: u32,
    pub(super) path: Vec<String>,
    pub(super) context: Context,
    pub(super) member: MemberCall,
}

impl ScopeVisitor<'_> {
    pub(in crate::embedded::walk) fn record_local_choice(
        &mut self,
        choice: Choice,
        span: (u32, u32),
        site: Option<UnprovenMemberQuery>,
    ) {
        self.member_query_proof
            .reads
            .local
            .push(Local { choice, span, site });
    }

    // Lookup order is independent of the declaration and the eventual call.
    pub(in crate::embedded::walk) fn note_choice_read(&mut self, kind: oxc_ast::AstKind<'_>) {
        match kind {
            oxc_ast::AstKind::ChainExpression(chain) => {
                let Some(member) = chain.expression.member_expression() else {
                    return;
                };
                let Some(key) = member.static_property_name().and_then(|name| name.as_str()) else {
                    return;
                };
                self.note_parameter_member_read(
                    member.object(),
                    key,
                    chain.span.start,
                    chain.span.end,
                );
            }
            oxc_ast::AstKind::StaticMemberExpression(member) if !member.optional => {
                self.note_parameter_member_read(
                    &member.object,
                    member.property.name.as_str(),
                    member.span.start,
                    member.span.end,
                );
            }
            oxc_ast::AstKind::ComputedMemberExpression(member) if !member.optional => {
                let Some(key) = member.static_property_name().and_then(|name| name.as_str()) else {
                    return;
                };
                self.note_parameter_member_read(
                    &member.object,
                    key,
                    member.span.start,
                    member.span.end,
                );
            }
            _ => {}
        }
    }

    fn note_parameter_member_read(
        &mut self,
        object: &oxc_ast::ast::Expression<'_>,
        key: &str,
        start_offset: u32,
        end_offset: u32,
    ) {
        if self.executor_options.executor_type_names.is_empty()
            || !self.scoped.parameters.has_annotations()
        {
            return;
        }
        let Some(start) = self.parameter_identity(object) else {
            return;
        };
        if !self.scoped.parameters.contains(start) {
            return;
        }
        let Some((start, mut path)) = self.parameter_path(object) else {
            return;
        };
        if self
            .member_query_proof
            .reads
            .lookups
            .get(&start_offset)
            .is_some_and(|existing| existing.path.len() > path.len())
        {
            return;
        }
        let mut origins = self.receiver_origins(object);
        if origins.is_empty() {
            origins.push(super::super::Origin::Binding(start, format!("\0{path:?}")));
        }
        path.push(key.to_owned());
        let context = self.parameter_context(start_offset);
        let proof = &mut self.member_query_proof;
        let member = MemberCall {
            sequence: 0,
            span: (start_offset, end_offset),
            origins,
            owner: context.function.unwrap_or_default(),
            event: proof.next_event,
            retain_literal_on_escape: true,
        };
        let lookup = Lookup {
            start,
            path,
            context,
            member,
        };
        proof.reads.lookups.insert(start_offset, lookup);
        proof.next_event += 1;
    }
}
