//! The repository callable each resolved call of a held-client projection names.
use crate::codebase::check_facts::CheckFactMap;
use crate::codebase::dependencies::extract::{CallableId, ValueExpression, ValueFlowFacts};
use crate::codebase::dependencies::graph::{
    KnownCallTargetRef, NodeId, ResolvedCallCandidateRef, ResolvedCallSite, TsFactLookup,
};
use crate::fx::FxHashMap;
use no_mistakes_postgres_rules::held_client::model::{CallTarget, CallableKey, FileId};
use std::path::{Path, PathBuf};

/// The target of a call inside a function to a module-level `const` function,
/// when the shared resolver left it without one.
///
/// The shared walk declares `function` declarations ahead but not a `const`, so
/// a helper below its caller has no target there. Every module-level binding is
/// in scope 0 before the walk starts, so a parameter or local that shadows the
/// name has a deeper scope. A call at module level has no caller: before the
/// `const` it fails at run time, so it stays without a target.
pub(super) fn module_const_target(
    file: &Path,
    site: &ResolvedCallSite,
    callee: &ValueExpression,
    flow: &ValueFlowFacts,
    path_to_id: &FxHashMap<PathBuf, FileId>,
    facts: &CheckFactMap,
) -> Option<CallTarget> {
    let ValueExpression::Named {
        name,
        scope: None | Some(0),
        ..
    } = callee
    else {
        return None;
    };
    site.caller_id?;
    let mut declared = flow
        .bindings
        .iter()
        .filter(|binding| binding.scope == 0 && binding.name == *name);
    let binding = declared.next().filter(|_| declared.next().is_none())?;
    let constant_function = binding.immutable
        && binding.invalidated_at.is_none()
        && matches!(binding.value, ValueExpression::Callable(_));
    if !constant_function {
        return None;
    }
    Some(CallTarget::RepoCallable {
        callee: CallableKey {
            file: *path_to_id.get(file)?,
            callable_id: lookup_callable_id(facts, file, name)?.0,
        },
        specifier: None,
        export_path: None,
        target_export: Some(name.clone()),
    })
}

pub(super) fn project_call_target(
    candidate: ResolvedCallCandidateRef<'_>,
    path_to_id: &FxHashMap<PathBuf, FileId>,
    facts: &CheckFactMap,
) -> CallTarget {
    let node_callable_id = match candidate.node {
        Some(NodeId::Symbol { callable_id, .. }) => *callable_id,
        _ => None,
    };
    match candidate.target {
        KnownCallTargetRef::ModuleExport {
            specifier,
            export_path,
            repository_target,
            callable_id,
        } => {
            if let Some((target_path, scope)) = repository_target {
                if let Some(&file_id) = path_to_id.get(target_path) {
                    let resolved_id = callable_id
                        .or(node_callable_id)
                        .or_else(|| lookup_callable_id(facts, target_path, scope));
                    if let Some(id) = resolved_id {
                        return CallTarget::RepoCallable {
                            callee: CallableKey {
                                file: file_id,
                                callable_id: id.0,
                            },
                            specifier: Some(specifier.to_owned()),
                            export_path: Some(export_path.to_owned()),
                            target_export: Some(scope.to_owned()),
                        };
                    }
                }
            }
            CallTarget::PackageExport {
                specifier: specifier.to_owned(),
                export_path: export_path.to_owned(),
            }
        }
        KnownCallTargetRef::RepositoryFunction { file, scope } => {
            let Some(&file_id) = path_to_id.get(file) else {
                return CallTarget::Unknown;
            };
            let Some(id) = node_callable_id.or_else(|| lookup_callable_id(facts, file, scope))
            else {
                return CallTarget::Unknown;
            };
            CallTarget::RepoCallable {
                callee: CallableKey {
                    file: file_id,
                    callable_id: id.0,
                },
                specifier: None,
                export_path: None,
                target_export: Some(scope.to_owned()),
            }
        }
        _ => CallTarget::Unknown,
    }
}

fn lookup_callable_id(facts: &CheckFactMap, file: &Path, scope: &str) -> Option<CallableId> {
    let tf = facts.get_ts_facts(file)?;
    tf.callable_bindings
        .iter()
        .find(|(s, name, _)| *s == 0 && name == scope)
        .map(|(_, _, id)| *id)
}
