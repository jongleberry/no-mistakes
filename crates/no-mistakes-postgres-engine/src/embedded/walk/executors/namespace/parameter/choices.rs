use super::super::{
    proof::capture_blocks, Choice, EscapeKind, MemberCall, MemberQueryProof, ScopeVisitor,
};
use super::{Context, UnprovenMemberQuery};
use crate::fx::{FxHashMap, FxHashSet};

#[derive(Default)]
pub(in crate::embedded::walk::executors::namespace) struct Reads {
    lookups: FxHashMap<u32, Lookup>,
    local: Vec<Local>,
}

struct Local {
    choice: Choice,
    span: (u32, u32),
    site: Option<UnprovenMemberQuery>,
}

struct Lookup {
    start: u32,
    path: Vec<String>,
    context: Context,
    member: MemberCall,
}

impl Lookup {
    fn replaced(&self, proof: &MemberQueryProof) -> bool {
        // Check the complete parameter path as well as writes through aliases.
        let fresh = proof.fresh_parameters.contains(&self.start);
        proof.replacements.get(&self.start).is_some_and(|writes| {
            writes
                .iter()
                .any(|write| write.reaches(&self.path, &self.context, fresh))
        }) || self.member.origins.iter().any(|origin| {
            proof.escapes.get(origin).is_some_and(|events| {
                events.iter().copied().any(|mut event| {
                    // Match the lookup's execution context without changing lexical
                    // ownership for direct calls and captured methods.
                    if let Some((owner, outer)) = proof.immediate_owners.get(&event.owner) {
                        event.owner = owner.unwrap_or_default();
                        event.in_loop |= outer.is_some();
                    }
                    event.kind == EscapeKind::MemberWrite
                        && capture_blocks(&event, &self.member, origin)
                })
            })
        })
    }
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
        let oxc_ast::AstKind::ChainExpression(chain) = kind else {
            return;
        };
        let Some(member) = chain.expression.member_expression() else {
            return;
        };
        let Some(key) = member.static_property_name().and_then(|name| name.as_str()) else {
            return;
        };
        if self.executor_options.executor_type_names.is_empty()
            || !self
                .executor_options
                .executor_names
                .iter()
                .any(|name| name == key)
        {
            return;
        }
        let Some((start, mut path)) = self.parameter_path(member.object()) else {
            return;
        };
        path.push(key.to_owned());
        let origins = self.member_origins(member.object());
        let context = self.parameter_context(chain.span.start);
        let proof = &mut self.member_query_proof;
        let member = MemberCall {
            sequence: 0,
            span: (chain.span.start, chain.span.end),
            origins,
            owner: context.function.unwrap_or_default(),
            event: proof.next_event,
            retain_literal_on_escape: true,
        };
        proof.reads.lookups.insert(
            chain.span.start,
            Lookup {
                start,
                path,
                context,
                member,
            },
        );
        proof.next_event += 1;
    }

    pub(in crate::embedded::walk) fn check_choice_reads(&mut self) {
        let proof = &mut self.member_query_proof;
        let reads = std::mem::take(&mut proof.reads);
        let valid: FxHashSet<_> = reads
            .lookups
            .iter()
            .filter(|(_, lookup)| !lookup.replaced(proof))
            .map(|(offset, _)| *offset)
            .collect();
        let gap = |choice: &Choice| {
            choice.reads.iter().find_map(|(offset, request)| {
                if !valid.contains(offset) {
                    request.reason
                } else {
                    None
                }
            })
        };
        for choice in proof.typed.choices.values_mut() {
            choice.gap = choice.gap.or_else(|| gap(choice));
        }
        let mut spans = FxHashSet::default();
        for local in reads.local {
            if let Some(reason) = gap(&local.choice) {
                spans.insert(local.span);
                if let Some(mut site) = local.site {
                    site.reason = Some(reason.into());
                    self.unproven_member_queries.push(site);
                }
            }
        }
        self.discard_call_spans_in(&spans);
    }
}
