fn collect_vitest_import_calls(facts: &TsFileFacts) -> (Vec<VitestImportCallFact>, bool) {
    let mut possible_factory = false;
    let calls = facts
        .function_calls
        .raw_slice()
        .iter()
        .filter_map(|call| {
            let (object, method) = call.callee.rsplit_once('.')?;
            match method {
                "mock" | "doMock" => {
                    possible_factory |= vitest_receiver(call, facts, object).is_some();
                    return None;
                }
                "importActual" | "importMock" => {}
                _ => return None,
            }
            let receiver = match vitest_receiver(call, facts, object)? {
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
        .collect();
    (calls, possible_factory)
}

pub(crate) fn classify_vitest_receiver_ref<'a>(
    call: &FunctionCall,
    facts: &'a TsFileFacts,
) -> Option<VitestReceiverRef<'a>> {
    let (object, method) = call.callee.rsplit_once('.')?;
    if !matches!(method, "importActual" | "importMock") {
        return None;
    }
    vitest_receiver(call, facts, object)
}

fn vitest_receiver<'a>(
    call: &FunctionCall,
    facts: &'a TsFileFacts,
    receiver: &str,
) -> Option<VitestReceiverRef<'a>> {
    if call.invocation != InvocationKind::Call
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
