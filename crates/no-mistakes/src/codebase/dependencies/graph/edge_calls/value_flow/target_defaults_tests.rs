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
                    repository_target: Some((file.clone(), "fallback".into())),
                    callable_id: None,
                }),
                FlowValue::Target(ResolvedCallTarget::RepositoryFunction {
                    file: file.clone(),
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
