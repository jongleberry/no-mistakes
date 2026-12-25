use super::TsFileFacts;
use crate::codebase::dependencies::extract::{CallTargetIdentity, ImportedBindingKind};

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct InjectedCallFact {
    pub(crate) callee: String,
    pub(crate) callee_binding_scope: Option<usize>,
    pub(crate) offset: u32,
    pub(crate) is_module_export: bool,
}

pub(crate) fn collect_injected_calls(facts: &TsFileFacts) -> Vec<InjectedCallFact> {
    facts
        .function_calls
        .raw_slice()
        .iter()
        .filter(|call| !call.is_callback)
        .filter(|call| {
            if call.target_identity == CallTargetIdentity::ModuleExport {
                let (head, member) = call.callee.split_once('.').unwrap_or((&call.callee, ""));
                facts.imported_bindings.iter().any(|binding| {
                    !binding.is_type_only
                        && binding.local == head
                        && (binding.kind == ImportedBindingKind::Namespace || member.is_empty())
                })
            } else {
                facts
                    .namespaces
                    .injected_paths
                    .iter()
                    .any(|(owner, _, _)| owner == &call.callee)
            }
        })
        .map(|call| InjectedCallFact {
            callee: call.callee.clone(),
            callee_binding_scope: call.callee_binding_scope,
            offset: call.offset,
            is_module_export: call.target_identity == CallTargetIdentity::ModuleExport,
        })
        .collect()
}
