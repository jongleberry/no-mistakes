use super::super::extract_held_client::HeldClosureGuard;
use super::super::extract_held_client_closure_scan::collect_release_names;
use super::super::extract_held_client_release::call_before_release;
use super::super::ImportCollector;
use super::{fresh, walk_statements, Guard, PathState};
use crate::extract::CallableId;
use oxc_ast::ast::Statement;

/// For each name a helper releases, records the calls proven to follow the release.
pub(in crate::extract) fn record_closure_guards(
    statements: &[Statement<'_>],
    owner: CallableId,
    collector: &mut ImportCollector,
) {
    let mut names = Vec::new();
    collect_release_names(statements, &mut names);
    names.sort_unstable();
    names.dedup();
    let proof = fresh::proof(statements, collector);
    for name in names {
        for required in std::iter::once(None).chain(proof.map(Some)) {
            let mut state = PathState::default();
            walk_statements(
                statements,
                &Guard {
                    name: &name,
                    collector,
                    locals: Vec::new(),
                    blocked: Vec::new(),
                    in_try: false,
                    nonthrowing: required.map(|proof| proof.release),
                },
                &mut state,
            );
            let name_scope = collector.callee_binding_scope(&name);
            let immediate_call = call_before_release(statements, &name);
            let guards = &mut collector.value_flow.held_client.closure_guards;
            guards.push(HeldClosureGuard {
                owner,
                name: name.clone(),
                requires_checkout: required.map(|proof| (proof.call, proof.connect)),
                name_scope,
                last_release: state.last_release,
                immediate_call,
                after_release: state.calls,
                released_regions: state.regions,
                exited_regions: state.exited,
            });
        }
    }
}
