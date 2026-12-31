use no_mistakes_ts_facts::extract::InvocationKind;
use super::*;
use crate::codebase::analysis_session::PathInterner;

fn site(target: ResolvedCallTarget) -> ResolvedCallSite {
    let mut s = ResolvedCallSite {
        file: std::sync::Arc::from(std::path::Path::new("saved-call.mts")),
        caller: None,
        caller_id: None,
        line: 1,
        offset: 0,
        invocation: InvocationKind::Call,
        source_callee: "call".into(),
        target,
        extras: None,
        target_node: None,
    };
    s.extras_mut().returned_from.push(("provider".into(), "make".into()));
    s
}

#[test]
fn widening_retains_each_target_kind_and_legacy_metadata() {
    let interner = PathInterner::new();
    for target in [
        ResolvedCallTarget::Global {
            name: "fetch".into(),
        },
        ResolvedCallTarget::ModuleExport {
            specifier: "provider".into(),
            export_path: "get".into(),
            repository_target: None,
            callable_id: None,
        },
        ResolvedCallTarget::RepositoryFunction {
            file: std::sync::Arc::from(std::path::Path::new("repo.mts")),
            scope: "handler".into(),
        },
        ResolvedCallTarget::Alternatives(std::sync::Arc::new(ResolvedCallAlternatives::new(
            vec![ResolvedCallCandidate {
                target: KnownCallTarget::Global {
                    name: "fetch".into(),
                },
                node: None,
            }],
            false,
        ))),
    ] {
        let mut call = site(target);
        let expected = call
            .targets()
            .map(|candidate| format!("{:?}", candidate.target))
            .collect::<Vec<_>>();
        call.set_alternatives(vec![site(ResolvedCallTarget::Unknown)]);
        let metadata = call.clone();
        widen(&interner, &mut call);
        assert!(call.has_unknown_target());
        assert_eq!(
            call.targets()
                .map(|candidate| format!("{:?}", candidate.target))
                .collect::<Vec<_>>(),
            expected
        );
        assert_eq!(call.alternatives(), metadata.alternatives());
        assert_eq!(call.returned_from(), metadata.returned_from());
    }
    let mut unknown = site(ResolvedCallTarget::Unknown);
    widen(&interner, &mut unknown);
    assert_eq!(unknown.target, ResolvedCallTarget::Unknown);
}
