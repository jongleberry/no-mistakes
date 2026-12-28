use super::call_demand_injected::{collect_injected_calls, InjectedCallFact};
use super::{demand_vec::DemandVec, TsFactPlan, TsFileFacts};
use crate::codebase::dependencies::extract::{
    CallTargetIdentity, CallableId, FunctionCall, ImportKind, ImportedBindingKind, InvocationKind,
};
use crate::codebase::dependencies::graph::compute_file_import_reachability;
use crate::fx::FxHashSet;
use std::collections::HashSet;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum VitestImportReceiver {
    Direct,
    Unproven { imported_from: Option<String> },
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum VitestReceiverRef<'a> {
    Direct,
    Unproven { imported_from: Option<&'a str> },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct VitestImportCallFact {
    pub(crate) line: u32,
    pub(crate) specifier: Option<String>,
    pub(crate) receiver: VitestImportReceiver,
    pub(crate) caller: Option<String>,
    pub(crate) caller_id: Option<CallableId>,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct ImportReachability {
    pub(crate) dependency: HashSet<CallableId>,
    pub(crate) callback_argument_scopes: FxHashSet<CallableId>,
    pub(crate) evaluation: HashSet<CallableId>,
    pub(crate) exported: HashSet<CallableId>,
    pub(crate) resource: HashSet<CallableId>,
    pub(crate) dynamic_import_reachers: HashSet<CallableId>,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct CallDemandState {
    pub(crate) vitest_import_calls: Vec<VitestImportCallFact>,
    pub(crate) vitest_import_calls_collected: bool,
    pub(crate) injected_calls: Vec<InjectedCallFact>,
    pub(crate) injected_calls_collected: bool,
    pub(crate) import_reachability: Option<Box<ImportReachability>>,
}

impl TsFileFacts {
    pub fn function_calls(&self) -> &[FunctionCall] {
        self.function_calls.as_slice("function_calls")
    }

    pub fn symbol_references(&self) -> &[FunctionCall] {
        self.symbol_references.as_slice("symbol_references")
    }

    pub(crate) fn has_function_calls(&self) -> bool {
        self.function_calls.is_present()
    }

    pub(crate) fn has_symbol_references(&self) -> bool {
        self.symbol_references.is_present()
    }

    pub(crate) fn raw_function_calls(&self) -> &[FunctionCall] {
        self.function_calls.raw_slice()
    }

    pub(crate) fn apply_call_demand(&mut self, plan: TsFactPlan, injected_require: bool) {
        if plan.imports || plan.function_calls {
            self.call_demand.vitest_import_calls = collect_vitest_import_calls(self);
            self.call_demand.vitest_import_calls_collected = true;
        }
        if !plan.function_calls && injected_require {
            self.call_demand.injected_calls = collect_injected_calls(self);
            self.call_demand.injected_calls_collected = true;
        }
        if !plan.function_calls || !plan.symbol_references {
            self.call_demand.import_reachability = precompute_import_reachability(self, plan);
        }
        if !plan.function_calls {
            self.function_calls = DemandVec::omitted();
        }
        if !plan.symbol_references {
            self.symbol_references = DemandVec::omitted();
            self.erased_references.clear();
            self.receiver_dispatch.objects.clear();
            self.receiver_dispatch.super_access.clear();
        }
    }
}

fn collect_vitest_import_calls(facts: &TsFileFacts) -> Vec<VitestImportCallFact> {
    facts
        .function_calls
        .raw_slice()
        .iter()
        .filter_map(|call| {
            let receiver = match classify_vitest_receiver_ref(call, facts)? {
                VitestReceiverRef::Direct => VitestImportReceiver::Direct,
                VitestReceiverRef::Unproven { imported_from } => VitestImportReceiver::Unproven {
                    imported_from: imported_from.map(str::to_owned),
                },
            };
            Some(VitestImportCallFact {
                line: call.line,
                specifier: call.static_arg.clone(),
                receiver,
                caller: call.caller.clone(),
                caller_id: call.caller_id,
            })
        })
        .collect()
}

pub(crate) fn classify_vitest_receiver_ref<'a>(
    call: &FunctionCall,
    facts: &'a TsFileFacts,
) -> Option<VitestReceiverRef<'a>> {
    let (receiver, method) = call.callee.rsplit_once('.')?;
    if call.invocation != InvocationKind::Call
        || !matches!(method, "importActual" | "importMock")
        || call.target_identity == CallTargetIdentity::RepositoryFunction
    {
        return None;
    }
    let (head, member) = receiver
        .split_once('.')
        .map_or((receiver, None), |(head, member)| (head, Some(member)));
    let binding = facts
        .imported_bindings
        .iter()
        .find(|b| call.callee_binding_scope.is_none() && !b.is_type_only && b.local == head);
    if let Some(binding) = binding {
        if binding.specifier == "vitest" {
            let direct = match member {
                Some("vi" | "vitest") => binding.kind == ImportedBindingKind::Namespace,
                None => {
                    binding.kind == ImportedBindingKind::Named
                        && matches!(binding.imported.as_str(), "vi" | "vitest")
                }
                _ => false,
            };
            return direct.then_some(VitestReceiverRef::Direct);
        }
        return Some(VitestReceiverRef::Unproven {
            imported_from: Some(binding.specifier.as_str()),
        });
    }
    if call.callee_binding_scope.is_none() && receiver == "vi" {
        return Some(VitestReceiverRef::Direct);
    }
    Some(VitestReceiverRef::Unproven {
        imported_from: None,
    })
}

fn precompute_import_reachability(
    facts: &TsFileFacts,
    plan: TsFactPlan,
) -> Option<Box<ImportReachability>> {
    if !plan.imports && !plan.resources {
        return None;
    }
    let has_scoped_import = plan.imports
        && (facts
            .imports
            .iter()
            .chain(&facts.namespaces.import_equals)
            .any(|imp| !imp.computed && imp.function_scope_id.is_some())
            || facts.call_demand.vitest_import_calls.iter().any(|call| {
                call.specifier.is_some()
                    && call.receiver == VitestImportReceiver::Direct
                    && call.caller_id.is_some()
            })
            || !facts.instance_field_imports.is_empty());
    let has_scoped_eval_import = plan.imports
        && facts.imports.iter().any(|imp| {
            !imp.computed
                && !matches!(imp.kind, ImportKind::Type | ImportKind::RequireResolve)
                && imp.function_scope_id.is_some()
        });
    let has_resources = plan.resources
        && (!facts.resource_calls.is_empty() || !facts.resource_diagnostics.is_empty());
    if !has_scoped_import && !has_scoped_eval_import && !has_resources {
        return None;
    }
    Some(Box::new(compute_file_import_reachability(
        facts,
        has_scoped_import,
        has_scoped_eval_import || has_resources,
        has_resources,
    )))
}
