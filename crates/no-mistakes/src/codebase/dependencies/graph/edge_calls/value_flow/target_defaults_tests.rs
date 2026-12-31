use super::*;
use crate::codebase::dependencies::extract::{CallableId, ValueExpression};
use crate::codebase::dependencies::graph::{
    CallableResolutionIndexes, ResolvedCallTarget, TsFactMap,
};
use std::path::PathBuf;
use std::sync::Arc;

#[test]
fn target_bound_arguments_handle_wrappers_binds_and_target_kinds() {
    let file = PathBuf::from("entry.mts");
    let target = (file.as_path(), CallableId(10));
    let mut facts = TsFactMap::default();
    let mut ts = crate::codebase::ts_source::facts::TsFileFacts::default();
    ts.callable_scope_ids.push((CallableId(10), "fallback".into()));
    facts.insert(file.clone(), ts);
    let indexes = CallableResolutionIndexes::default();

    let wrapped = FlowValue::Returned {
        factory: vec![],
        receiver: None,
        executor: Box::new(FlowValue::Bound {
            target: Box::new(FlowValue::Choice(vec![
                FlowValue::Target(ResolvedCallTarget::ModuleExport {
                    specifier: "./m.mjs".into(),
                    export_path: "fallback".into(),
                    repository_target: Some(Box::new((std::sync::Arc::from(file.as_path()), "fallback".into()))),
                    callable_id: None,
                }),
                FlowValue::Target(ResolvedCallTarget::RepositoryFunction {
                    file: std::sync::Arc::from(file.as_path()),
                    scope: "fallback".into(),
                }),
                FlowValue::Uncallable,
            ])),
            arguments: vec![
                BoundArguments::Known {
                    file: file.clone(),
                    arguments: Arc::new(vec![ValueExpression::Unknown]),
                    spread_at: None,
                    defined_literals: vec![0],
                },
                BoundArguments::Opaque,
            ],
        }),
    };
    let mut layouts = Vec::new();
    target_bound_arguments(&wrapped, target, 1, &indexes, &facts, &mut layouts);
    assert_eq!(layouts.len(), 2);
    assert!(matches!(layouts[0], BoundArgument::Unknown));

    let non_written = apply_bound_prefix(BoundArgument::Unknown, &[]);
    assert!(matches!(non_written, BoundArgument::Unknown));
}

#[test]
fn choice_nullishness_preserves_non_nullish_branches() {
    let target = FlowValue::Bound {
        target: Box::new(FlowValue::Target(ResolvedCallTarget::RepositoryFunction {
            file: std::sync::Arc::from(std::path::Path::new("entry.mts")),
            scope: "fallback".into(),
        })),
        arguments: vec![],
    };
    let non_nullish = FlowValue::Choice(vec![FlowValue::NonNullishUnknown, target]);
    assert!(!non_nullish.may_be_nullish());

    let nested = FlowValue::Choice(vec![FlowValue::NonNullishUnknown, FlowValue::Unknown]);
    assert!(nested.may_be_nullish());
    assert!(!nested.without_nullish().may_be_nullish());

    let stripped = FlowValue::Choice(vec![
        FlowValue::NonNullishUnknown,
        FlowValue::Undefined,
    ])
    .without_nullish();
    assert!(!stripped.may_be_nullish());
    let FlowValue::Choice(branches) = stripped else {
        panic!("expected Choice");
    };
    assert_eq!(branches.len(), 1);

    let possible = FlowValue::Possible(Box::new(FlowValue::Unknown)).without_nullish();
    assert!(!possible.may_be_nullish());
    assert!(matches!(possible, FlowValue::Possible(_)));

    let nullable_returned = FlowValue::Returned {
        factory: vec![("./f.mjs".into(), "make".into())],
        executor: Box::new(FlowValue::Unknown),
        receiver: None,
    };
    assert!(nullable_returned.may_be_nullish());
    let narrowed_returned = nullable_returned.without_nullish();
    assert!(!narrowed_returned.may_be_nullish());
    assert!(matches!(
        &narrowed_returned,
        FlowValue::Returned { factory, .. } if factory.len() == 1
    ));
    assert!(matches!(
        bound_argument(&narrowed_returned, 0),
        BoundArgument::Unknown
    ));

    let known_returned = FlowValue::Returned {
        factory: vec![("./f.mjs".into(), "make".into())],
        executor: Box::new(FlowValue::Callable {
            file: PathBuf::from("entry.mts"),
            scope: "noop".into(),
            id: CallableId(1),
        }),
        receiver: None,
    };
    assert!(!known_returned.may_be_nullish());
}
