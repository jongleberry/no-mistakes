//! Final validation of parameter-property reads used by executor choices.
use super::super::{proof::capture_blocks, Choice, EscapeKind, MemberQueryProof, ScopeVisitor};
use super::choices::Lookup;
use super::Replacement;
use crate::embedded::receiver_types::{ReadKey, Requirement};
use crate::fx::FxHashSet;

fn escaped_write_reaches(
    lookup: &Lookup,
    proof: &MemberQueryProof,
    proven_writes: &FxHashSet<u32>,
) -> bool {
    lookup.member.origins.iter().any(|origin| {
        proof.escapes.get(origin).is_some_and(|events| {
            events.iter().copied().any(|event| {
                event.kind == EscapeKind::MemberWrite
                    && !proven_writes.contains(&event.event)
                    && capture_blocks(&event.in_execution_context(proof), &lookup.member, origin)
            })
        })
    })
}

fn reaching_writes<'a>(
    lookup: &Lookup,
    proof: &MemberQueryProof,
    writes: &'a [Replacement],
) -> (bool, Vec<&'a Replacement>) {
    let fresh = proof.fresh_parameters.contains(&lookup.start);
    let reaching: Vec<_> = writes
        .iter()
        .filter(|write| write.reaches(&lookup.path, &lookup.context, fresh))
        .collect();
    // Check the complete parameter path as well as writes through aliases.
    // The direct member write itself also revokes the object's query receiver;
    // once that exact write is typed, it is not an opaque alias write.
    let proven_writes = reaching
        .iter()
        .filter(|write| write.provable(&lookup.path))
        .map(|write| write.event())
        .collect();
    let valid = !escaped_write_reaches(lookup, proof, &proven_writes)
        && reaching.iter().all(|write| write.provable(&lookup.path));
    (valid, reaching)
}

fn replacement_additions(
    choice: &Choice,
    valid: &FxHashSet<u32>,
    states: &crate::fx::FxHashMap<u32, (bool, Vec<Replacement>)>,
    reads: &super::choices::Reads,
    parameters: &crate::embedded::receiver_types::Parameters,
) -> Vec<(ReadKey, Requirement)> {
    let mut additions = Vec::new();
    for ((offset, _), request) in &choice.reads {
        if !valid.contains(offset) {
            continue;
        }
        let Some(lookup) = reads.lookups.get(offset) else {
            continue;
        };
        for write in states
            .get(offset)
            .into_iter()
            .flat_map(|(_, writes)| writes)
        {
            if let Some(Some(requirement)) = write.requirement(parameters, &lookup.path, request) {
                additions.push(((*offset, Some(write.proof_key())), requirement));
            }
        }
    }
    additions
}

impl ScopeVisitor<'_> {
    pub(in crate::embedded::walk) fn check_choice_reads(&mut self) {
        let proof = &mut self.member_query_proof;
        let member_write_escape = proof
            .escapes
            .values()
            .flatten()
            .any(|event| event.kind == EscapeKind::MemberWrite);
        if proof.replacements.is_empty() && !member_write_escape {
            return;
        }
        let mut reads = std::mem::take(&mut proof.reads);
        let local_choices = std::mem::take(&mut reads.local);
        let replacements = std::mem::take(&mut proof.replacements);
        let states: crate::fx::FxHashMap<_, _> = reads
            .lookups
            .iter()
            .map(|(offset, lookup)| {
                let writes = replacements
                    .get(&lookup.start)
                    .map(Vec::as_slice)
                    .unwrap_or(&[]);
                let (valid, reaching) = reaching_writes(lookup, proof, writes);
                (
                    *offset,
                    (valid, reaching.into_iter().cloned().collect::<Vec<_>>()),
                )
            })
            .collect();
        let valid: FxHashSet<_> = states
            .iter()
            .filter(|(_, (valid, _))| *valid)
            .map(|(offset, _)| *offset)
            .collect();
        let mut choices = std::mem::take(&mut proof.typed.choices);
        for (seq, choice) in &mut choices {
            let additions =
                replacement_additions(choice, &valid, &states, &reads, &self.scoped.parameters);
            if !additions.is_empty() {
                choice.reads.extend(additions);
                proof.typed.requests.insert(*seq, choice.request());
            }
        }
        proof.typed.choices = choices;
        let gap = |choice: &Choice| {
            choice.reads.iter().find_map(|((offset, _), request)| {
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
        for local in local_choices {
            let mut proven_choice = local.choice.clone();
            let additions = replacement_additions(
                &proven_choice,
                &valid,
                &states,
                &reads,
                &self.scoped.parameters,
            );
            let replacement_unproven = !additions.is_empty() && {
                proven_choice.reads.extend(additions);
                !proven_choice
                    .request()
                    .proven_locally(&self.scoped.parameters.module)
            };
            let reason = gap(&local.choice).or_else(|| {
                replacement_unproven.then(|| {
                    proven_choice
                        .reads
                        .values()
                        .find_map(|request| request.reason)
                        .unwrap_or("unproven executor property")
                })
            });
            if let Some(reason) = reason {
                spans.insert(local.span);
                if let Some(mut site) = local.site {
                    site.reason = Some(reason.into());
                    self.unproven_member_queries.push(site);
                }
            }
        }
        self.member_query_proof.replacements = replacements;
        self.discard_call_spans_in(&spans);
    }
}
