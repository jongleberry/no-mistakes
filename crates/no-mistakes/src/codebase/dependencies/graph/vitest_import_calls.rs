pub(crate) use crate::codebase::ts_source::facts::VitestReceiverRef as VitestReceiver;
use crate::codebase::ts_source::facts::{
    classify_vitest_receiver_ref, TsFileFacts, VitestImportReceiver,
};

pub(crate) struct VitestImportCall<'a> {
    pub(crate) caller: Option<&'a str>,
    pub(crate) caller_id: Option<crate::codebase::dependencies::extract::CallableId>,
    pub(crate) line: u32,
    pub(crate) specifier: &'a str,
    pub(crate) computed: bool,
    pub(crate) receiver: VitestReceiver<'a>,
}

pub(crate) fn vitest_import_calls(facts: &TsFileFacts) -> Vec<VitestImportCall<'_>> {
    if facts.call_demand.vitest_import_calls_collected {
        return facts
            .call_demand
            .vitest_import_calls
            .iter()
            .map(|call| VitestImportCall {
                caller: call.caller.as_deref(),
                caller_id: call.caller_id,
                line: call.line,
                specifier: call.specifier.as_deref().unwrap_or("<computed>"),
                computed: call.specifier.is_none(),
                receiver: match &call.receiver {
                    VitestImportReceiver::Direct => VitestReceiver::Direct,
                    VitestImportReceiver::Unproven { imported_from } => VitestReceiver::Unproven {
                        imported_from: imported_from.as_deref(),
                    },
                },
            })
            .collect();
    }
    facts
        .function_calls()
        .iter()
        .filter_map(|call| {
            let receiver = classify_vitest_receiver_ref(call, facts)?;
            Some(VitestImportCall {
                caller: call.caller.as_deref(),
                caller_id: call.caller_id,
                line: call.line,
                specifier: call.static_arg.as_deref().unwrap_or("<computed>"),
                computed: call.static_arg.is_none(),
                receiver,
            })
        })
        .collect()
}
