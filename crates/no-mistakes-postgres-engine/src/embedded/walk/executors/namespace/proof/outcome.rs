use super::super::{Escape, EscapeKind, MemberCall, MemberQueryProof, Origin};

pub(super) enum EscapeOutcome {
    Clean,
    Immediate,
    Deferred(Vec<(u32, u32)>),
}

impl EscapeOutcome {
    pub(super) fn merge(&mut self, other: Self) {
        match (&mut *self, other) {
            (_, Self::Clean) | (Self::Immediate, _) => {}
            (_, Self::Immediate) => *self = Self::Immediate,
            (Self::Clean, Self::Deferred(spans)) => *self = Self::Deferred(spans),
            (Self::Deferred(existing), Self::Deferred(more)) => {
                for span in more {
                    if !existing.contains(&span) {
                        existing.push(span);
                    }
                }
            }
        }
    }
}

pub(super) fn classify(call: &MemberCall, proof: &MemberQueryProof, defer: bool) -> EscapeOutcome {
    let mut outcome = EscapeOutcome::Clean;
    for origin in &call.origins {
        classify_origin(
            origin,
            call,
            proof,
            defer,
            |escape, call, origin| blocks(escape, call, origin, proof),
            &mut outcome,
        );
        if matches!(outcome, EscapeOutcome::Immediate) {
            break;
        }
    }
    outcome
}

pub(super) fn classify_capture(
    call: &MemberCall,
    proof: &MemberQueryProof,
    defer: bool,
) -> EscapeOutcome {
    let mut outcome = EscapeOutcome::Clean;
    for origin in &call.origins {
        classify_origin(
            origin,
            call,
            proof,
            defer,
            super::capture_blocks,
            &mut outcome,
        );
        if matches!(outcome, EscapeOutcome::Immediate) {
            break;
        }
    }
    outcome
}

fn classify_origin(
    origin: &Origin,
    call: &MemberCall,
    proof: &MemberQueryProof,
    defer: bool,
    blocks_escape: impl Copy + Fn(&Escape, &MemberCall, &Origin) -> bool,
    outcome: &mut EscapeOutcome,
) {
    if let Some(escapes) = proof.escapes.get(origin) {
        for escape in escapes {
            if !blocks_escape(escape, call, origin) {
                continue;
            }
            match escape.call_span.filter(|_| defer) {
                Some(span) => outcome.merge(EscapeOutcome::Deferred(vec![span])),
                None => {
                    *outcome = EscapeOutcome::Immediate;
                    return;
                }
            }
        }
    }
    if let Origin::Export(module, _) = origin {
        classify_origin(
            &Origin::Module(module.clone()),
            call,
            proof,
            defer,
            blocks_escape,
            outcome,
        );
    }
}

fn blocks(escape: &Escape, call: &MemberCall, origin: &Origin, proof: &MemberQueryProof) -> bool {
    if call.retain_literal_on_escape && escape.kind != EscapeKind::MemberWrite {
        return false;
    }
    let mut owner = call.owner;
    let mut escape = *escape;
    if escape.kind == EscapeKind::MemberWrite {
        if let Some((caller, _)) = proof.immediate_owners.get(&owner) {
            owner = caller.unwrap_or_default();
        }
        escape = escape.in_execution_context(proof);
    }
    let ordered = escape.event < call.event || escape.owner != owner || escape.in_loop;
    if !ordered {
        return false;
    }
    match origin {
        Origin::Export(_, _) => escape.kind != EscapeKind::Passed,
        Origin::Binding(_, _) | Origin::Module(_) => true,
    }
}
