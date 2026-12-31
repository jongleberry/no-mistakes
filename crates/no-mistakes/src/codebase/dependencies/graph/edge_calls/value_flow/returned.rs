use super::{ValueFlowResolution, FlowValue, BoundArguments, TsFactLookup, invocation_argument, ResolvedCallTarget, resolve_exported_callable, ExportResolutionTrace, ExportedCallableResolution, agreed_value, CallableFileIndex, ValueExpression, CallableResolutionIndexes};

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum ActiveCall {
    Site(u32, u32),
    Returns(super::CallableId),
}

impl ValueFlowResolution<'_, '_> {
    pub(super) fn returned(&mut self, path: &std::path::Path, offset: u32, end: u32) -> FlowValue {
        // Resolving the callee may itself follow calls before we know its identity.
        let key = (path.to_path_buf(), ActiveCall::Site(offset, end));
        if !self.calls_visiting.insert(key.clone()) {
            return FlowValue::Unknown;
        }
        let mut factory = None;
        let mut is_async = false;
        let mut possible = false;
        let result = self
            .indexes
            .file(self.facts, path)
            .and_then(|file| file.values.calls.get(&(offset, end)).cloned())
            .map(|call| {
                let target = self.value(path, &call.callee);
                if call.bound {
                    return target.map_executor(|target| {
                        let (target, mut arguments) = match target {
                            FlowValue::Bound { target, arguments } => (target, arguments),
                            target => (Box::new(target), Vec::new()),
                        };
                        arguments.push(BoundArguments::Known {
                            file: path.to_path_buf(),
                            arguments: std::sync::Arc::clone(&call.arguments),
                            spread_at: call.spread_at,
                            defined_literals: if self.cache.ownership_callbacks {
                                let facts = self.facts.get_ts_facts(path);
                                (0..call.arguments.len())
                                    .filter(|&slot| invocation_argument::defined_literal(facts, &call, slot))
                                    .collect()
                            } else {
                                Vec::new()
                            },
                        });
                        FlowValue::Bound { target, arguments }
                    });
                }
                let mut target = target;
                loop {
                    target = match target {
                        FlowValue::Possible(inner) => {
                            possible = true;
                            *inner
                        }
                        FlowValue::Bound { target, .. }
                        | FlowValue::Provenance {
                            executor: target, ..
                        } => *target,
                        value => {
                            target = value;
                            break;
                        }
                    };
                }

                if let FlowValue::Target(ResolvedCallTarget::ModuleExport {
                    specifier,
                    export_path,
                    ..
                }) = &target
                {
                    factory = Some((specifier.to_string(), export_path.to_string()));
                }
                let target = match target {
                    FlowValue::Callable { file, id, .. } => Some((file, id)),
                    FlowValue::Target(ResolvedCallTarget::ModuleExport {
                        repository_target: Some(target),
                        callable_id: Some(id),
                        ..
                    }) => Some((target.0.to_path_buf(), id)),
                    FlowValue::Target(ResolvedCallTarget::ModuleExport {
                        specifier,
                        export_path,
                        ..
                    }) => self
                        .resolver
                        .resolve(&specifier, path)
                        .and_then(|file| {
                            self.inputs
                                .graph_files
                                .visible_path(&file)
                                .map(std::path::Path::to_path_buf)
                        })
                        .and_then(|file| {
                            match resolve_exported_callable(
                                self.inputs,
                                self.facts,
                                self.resolver,
                                &file,
                                &export_path,
                                self.indexes,
                                &mut ExportResolutionTrace::default(),
                            ) {
                                ExportedCallableResolution::Callable(file, _, Some(id)) => {
                                    Some((file, id))
                                }
                                _ => None,
                            }
                        }),
                    _ => None,
                };
                let Some((file, id)) = target else {
                    return FlowValue::Unknown;
                };
                let Some(index) = self.indexes.file(self.facts, &file) else {
                    return FlowValue::Unknown;
                };
                if index.values.generator_callables.contains(&id) {
                    return FlowValue::Uncallable;
                }
                is_async = index.values.async_callables.contains(&id);
                let Some(returns) = index.values.returns.get(&id) else {
                    return FlowValue::Unknown;
                };
                let previous_execution = self.executing_read;
                if !is_async {
                    self.enter_returned_read(path, &call, &file, id);
                }
                let previous = self.acquisition_context.take();
                self.acquisition_context = index.values.receiver_mutations.as_ref().map(|_| {
                    self.make_receiver_use(path, &call, previous.clone(), Some((&file, id, false)))
                });
                let previous_foreign = self.foreign_acquisition;
                self.foreign_acquisition |= file != path
                    && self.replacements.is_some_and(|catalog| {
                        catalog.possible_repeat(path, call.offset, call.context)
                    });
                let direct = identity_parameter_slot(&index, returns)
                    .and_then(|slot| self.invocation_argument(path, &call, slot))
                    .filter(|value| generator_flow_value(self.facts, self.indexes, value));
                let value = if let Some(value) = direct {
                    value
                } else {
                    self.return_agreement(&file, id, returns)
                };
                self.foreign_acquisition = previous_foreign;
                if self.acquisition_context.is_some() {
                    self.seal_receiver_acquisition();
                }
                self.acquisition_context = previous;
                self.executing_read = previous_execution;
                self.record_receiver_use(path, &call, &value, Some((&file, id, false)));
                value
            })
            .unwrap_or(FlowValue::Unknown);
        self.calls_visiting.remove(&key);
        let mut result = result;
        if is_async {
            result = result.awaited();
        }
        let result = with_factory_origin(factory, result);
        let result = if possible {
            FlowValue::Possible(Box::new(result))
        } else {
            result
        };
        if is_async {
            FlowValue::Promise(Box::new(result))
        } else {
            result
        }
    }

    fn return_agreement(
        &mut self,
        file: &std::path::Path,
        id: super::CallableId,
        returns: &[ValueExpression],
    ) -> FlowValue {
        // Distinct recursive sites share the same return list. Expanding it again
        // while active visits permutations of the branches. Keep uncertainty on
        // this path only: a sibling may have different arguments or receivers.
        if let [only] = returns {
            return agreed_value(vec![self.value(file, only)]);
        }
        let key = (file.to_path_buf(), ActiveCall::Returns(id));
        if !self.calls_visiting.insert(key.clone()) {
            return FlowValue::Unknown;
        }
        let values = returns.iter().map(|value| self.value(file, value)).collect();
        self.calls_visiting.remove(&key);
        agreed_value(values)
    }
}

include!("returned_identity.rs");
include!("returned_factory_origin.rs");
