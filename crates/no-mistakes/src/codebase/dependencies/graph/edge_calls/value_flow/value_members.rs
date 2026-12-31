use super::{ValueFlowResolution, FlowValue, ExportedCallableResolution, ResolvedCallTarget, BoundArguments};

impl ValueFlowResolution<'_, '_> {
    pub(in super::super) fn member(&mut self, base: FlowValue, member: &str) -> FlowValue {
        self.project_default_origins(member);
        let value = self.member_value(base, member);
        let value = if self.receiver_origin_invalidated() {
            // Timed receiver invalidation also owns an initially Known direct
            // import target; retaining that target would resurrect the old method.
            self.replacement_read = true;
            FlowValue::Unknown
        } else if self.receiver_origin_possible() {
            // Newly recovered escapes widen the original candidate; historical
            // definite mutations above keep their existing Unknown semantics.
            FlowValue::Possible(Box::new(value))
        } else {
            value
        };
        self.snapshot_receiver_origins();
        value
    }
    pub(in super::super) fn member_value(&mut self, base: FlowValue, member: &str) -> FlowValue {
        match base {
            FlowValue::Possible(value) => {
                FlowValue::Possible(Box::new(self.member_value(*value, member)))
            }
            FlowValue::Choice(values) => {
                let projected: Vec<_> = values
                    .into_iter()
                    .map(|value| self.member_value(value, member))
                    .collect();
                if projected
                    .iter()
                    .all(|value| matches!(value, FlowValue::Unknown))
                {
                    FlowValue::Unknown
                } else {
                    FlowValue::Choice(projected)
                }
            }
            FlowValue::TypedObject {
                executor,
                mut properties,
            } => {
                let value = self.member_value(*executor, member);
                Self::annotate(
                    value,
                    properties.remove(member).unwrap_or(FlowValue::Unknown),
                )
            }
            FlowValue::Returned {
                factory,
                executor,
                receiver,
            } => {
                let value = match receiver {
                    Some(receiver) => self.member_value(FlowValue::Target(receiver), member),
                    None => self.member_value(*executor, member),
                };
                FlowValue::Provenance {
                    executor: Box::new(value),
                    typed: Vec::new(),
                    members: factory
                        .into_iter()
                        .map(|(module, export)| (module, export, member.to_owned()))
                        .collect(),
                    receiver_factories: Vec::new(),
                }
            }
            FlowValue::Provenance {
                executor,
                typed,
                members,
                receiver_factories,
            } => self.project_provenance(*executor, typed, members, receiver_factories, member),
            FlowValue::Array { file, fields } if member.parse::<usize>().is_ok() => {
                fields.get(member).map_or(FlowValue::Undefined, |value| {
                    self.receiver_field_value(&file, value)
                })
            }
            FlowValue::Object {
                file,
                fields,
                null_prototype,
            } => fields.get(member).map_or_else(
                || {
                    if !null_prototype && inherited_object_member(member) {
                        FlowValue::Unknown
                    } else {
                        FlowValue::Undefined
                    }
                },
                |value| self.receiver_field_value(&file, value),
            ),
            FlowValue::CallbackObject { value, specifier, export_path } => {
                let value = self.member_value(*value, member);
                callback_member(value, specifier, member_path(&export_path, member))
            }
            FlowValue::CallbackNamespace { file, specifier, export_path } => {
                // A wildcard lookup would also trace unrelated star re-exports.
                let export_path = member_path(&export_path, member);
                let indexes = self.cache.stage_indexes.get_or_init(|| self.indexes.for_value_imports());
                let (repository_target, callable_id) = match self.resolve_value_export(&file, member, indexes) {
                    ExportedCallableResolution::Value(file, local) => {
                        let value = self.named(&file, &local, Some(0), u32::MAX, None, None);
                        if !indexes.file(self.facts, &file).is_some_and(|index| index.values.factory_binding(0, &local)) {
                            return callback_member(value, specifier, export_path);
                        }
                        return callback_export(value, specifier, export_path);
                    }
                    ExportedCallableResolution::Namespace(file) => {
                        return FlowValue::CallbackNamespace { file, specifier, export_path };
                    }
                    ExportedCallableResolution::Callable(file, scope, id) => (Some((file, scope)), id),
                    ExportedCallableResolution::Ambiguous(_)
                    | ExportedCallableResolution::Unknown | ExportedCallableResolution::Absent => {
                        return FlowValue::Unknown;
                    }
                    _ => (None, None),
                };
                FlowValue::Target(ResolvedCallTarget::ModuleExport {
                    specifier: self.inputs.interner.intern_str(specifier),
                    export_path: self.inputs.interner.intern_str(export_path),
                    repository_target: repository_target.map(|(f, s)| Box::new((self.inputs.interner.intern_path(f), self.inputs.interner.intern_str(s)))),
                    callable_id,
                })
            }
            FlowValue::Target(ResolvedCallTarget::ModuleExport {
                specifier,
                export_path,
                ..
            }) if !specifier.is_empty() => FlowValue::Target(ResolvedCallTarget::ModuleExport {
                specifier,
                export_path: self.inputs.interner.intern_str(member_path(&export_path, member)),
                repository_target: None,
                callable_id: None,
            }),
            _ => FlowValue::Unknown,
        }
    }
}

fn inherited_object_member(member: &str) -> bool {
    [
        "constructor", "toString", "toLocaleString", "valueOf", "hasOwnProperty",
        "isPrototypeOf", "propertyIsEnumerable", "__proto__", "__defineGetter__",
        "__defineSetter__", "__lookupGetter__", "__lookupSetter__",
    ]
    .contains(&member)
}

fn member_path(export_path: &str, member: &str) -> String {
    if export_path.is_empty() {
        member.to_owned()
    } else {
        format!("{export_path}.{member}")
    }
}

// Retain the authored selector while following static object fields to their
// runtime callable. Missing fields never become configured assertions.
fn callback_member(value: FlowValue, specifier: String, export_path: String) -> FlowValue {
    match value {
        FlowValue::Callable { file, scope, id } => FlowValue::Target(ResolvedCallTarget::ModuleExport {
            specifier: std::sync::Arc::from(specifier),
            export_path: std::sync::Arc::from(export_path),
            repository_target: Some(Box::new((std::sync::Arc::from(file), std::sync::Arc::from(scope)))),
            callable_id: Some(id),
        }),
        FlowValue::Object { .. } | FlowValue::Array { .. } => FlowValue::CallbackObject {
            value: Box::new(value),
            specifier,
            export_path,
        },
        _ => value,
    }
}

// An opaque exported factory still has a configured identity. Do not apply
// this fallback to missing object fields, which have no proven export.
fn callback_export(value: FlowValue, specifier: String, export_path: String) -> FlowValue {
    value.map_executor(|value| match value {
        FlowValue::Unknown | FlowValue::Choice(_) => FlowValue::Bound {
            target: Box::new(FlowValue::Target(ResolvedCallTarget::ModuleExport {
                specifier: std::sync::Arc::from(specifier),
                export_path: std::sync::Arc::from(export_path),
                repository_target: None,
                callable_id: None,
            })),
            arguments: vec![BoundArguments::Opaque],
        },
        FlowValue::Returned { factory, executor, receiver } => FlowValue::Returned {
            factory,
            executor: Box::new(callback_export(*executor, specifier, export_path)),
            receiver,
        },
        _ => callback_member(value, specifier, export_path),
    })
}
