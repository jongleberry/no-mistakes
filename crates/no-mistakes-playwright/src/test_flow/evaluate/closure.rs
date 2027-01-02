use crate::test_flow::{CallbackKind, ContainerReferences, Function};
use no_mistakes_ts_facts::fx::FxHashMap;
use oxc_semantic::SymbolId;
use std::{path::Path, sync::Arc};

pub(in crate::test_flow::evaluate) struct CallbackClosure<'a, T> {
    pub file: &'a Path,
    pub function: Arc<Function>,
    pub kind: CallbackKind,
    pub captures_fixture: bool,
    pub unproven: bool,
    pub captures: FxHashMap<SymbolId, T>,
}

pub(in crate::test_flow::evaluate) fn capture_values<T: Clone>(
    bindings: &FxHashMap<SymbolId, T>,
    refs: &ContainerReferences,
) -> FxHashMap<SymbolId, T> {
    let mut captures = FxHashMap::default();
    let ids = refs
        .bindings
        .iter()
        .chain(&refs.invoked_bindings)
        .chain(&refs.active_bindings)
        .chain(&refs.read_roots);
    for id in ids {
        if let Some(value) = bindings.get(id) {
            captures.insert(*id, value.clone());
        }
    }
    captures
}

pub(in crate::test_flow::evaluate) fn executable_refs(refs: &ContainerReferences) -> bool {
    !refs.uses_this && !refs.uses_hook_object && !refs.active_hook_object
}

pub(in crate::test_flow::evaluate) fn closure_kind(
    param_use: crate::test_flow::CallbackParamUse,
    captures: CallbackKind,
    fixture: bool,
) -> CallbackKind {
    let kind = param_use.kind.max(captures);
    if fixture || param_use.unawaited {
        kind.max(CallbackKind::ImmediateOp)
    } else {
        kind
    }
}

pub(in crate::test_flow::evaluate) fn unproven(
    param_use: crate::test_flow::CallbackParamUse,
    captures: CallbackKind,
    fixture: bool,
) -> bool {
    param_use.unawaited || (param_use.is_async && captures != CallbackKind::Safe) || fixture
}

pub(in crate::test_flow::evaluate) fn bound_closure<'a, T: Clone>(
    closure: &std::rc::Rc<CallbackClosure<'a, T>>,
) -> std::rc::Rc<CallbackClosure<'a, T>> {
    std::rc::Rc::new(CallbackClosure {
        file: closure.file,
        function: closure.function.clone(),
        kind: closure.kind,
        captures_fixture: closure.captures_fixture,
        unproven: false,
        captures: closure.captures.clone(),
    })
}
