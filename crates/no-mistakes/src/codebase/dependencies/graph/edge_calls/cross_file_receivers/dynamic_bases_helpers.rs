#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
struct ResolvedBase {
    anchor: (std::path::PathBuf, CallableId),
    intermediates: Vec<SubclassEntry>,
}

#[derive(Clone, Default)]
struct ResolvedBases {
    bases: Vec<ResolvedBase>,
    may_be_undefined: bool,
    may_be_nullish: bool,
}

impl ResolvedBases {
    fn extend_fallback(&mut self, fallback: Self) {
        self.bases.extend(fallback.bases);
        self.may_be_undefined = fallback.may_be_undefined;
        self.may_be_nullish = fallback.may_be_nullish;
    }
}

#[derive(Clone, Copy)]
struct ParamEnv<'a> {
    args: &'a [ResolvedBases],
    spread_at: Option<usize>,
}

impl ParamEnv<'static> {
    const EMPTY: Self = Self { args: &[], spread_at: None };
}

enum MemberLookup<'a> {
    Namespace(&'a IndexedImportedBinding, String),
    Field(&'a crate::codebase::dependencies::extract::ValueExpression),
}

fn is_live(
    invalidated_at: Option<u32>,
    mutation_contexts: &FxHashSet<Option<CallableId>>,
    offset: u32,
    context: Option<CallableId>,
) -> bool {
    invalidated_at.is_none_or(|cutoff| offset < cutoff)
        && mutation_contexts.iter().all(|writer| *writer == context)
}

fn binding_is_live(
    binding: &crate::codebase::dependencies::extract::ValueBinding,
    offset: u32,
    context: Option<CallableId>,
) -> bool {
    binding.immutable || is_live(binding.invalidated_at, &binding.mutation_contexts, offset, context)
}

impl HeritageResolver<'_, '_> {
    fn resolve_call_bases(
        &self,
        file: &std::path::Path,
        offset: u32,
        end: u32,
        active_callee: Option<CallableId>,
        param_env: ParamEnv<'_>,
        depth: usize,
    ) -> ResolvedBases {
        use crate::codebase::dependencies::extract::ValueExpression;
        let Some(index) = self.indexes.file(self.facts, file) else {
            return ResolvedBases::default();
        };
        let Some(call) = index.values.calls.get(&(offset, end)) else {
            return ResolvedBases::default();
        };
        let callees = self.resolve_callees(file, &call.callee, depth + 1);
        if callees.is_empty() {
            return ResolvedBases::default();
        }
        let fixed_len = call.spread_at.unwrap_or(call.arguments.len());
        let arg_envs: Vec<ResolvedBases> = call.arguments[..fixed_len]
            .iter()
            .map(|arg| self.resolve_bases(file, arg, active_callee, param_env, depth + 1))
            .collect();
        let callee_env = ParamEnv { args: &arg_envs, spread_at: call.spread_at };
        let mut out = ResolvedBases::default();
        for (callee_file, callee_id) in callees {
            let (Some(callee_facts), Some(callee_index)) = (
                self.facts.get_ts_facts(&callee_file),
                self.indexes.file(self.facts, &callee_file),
            ) else {
                continue;
            };
            for &class_id in callee_facts
                .receiver_dispatch
                .returned_classes
                .get(&callee_id)
                .into_iter()
                .flatten()
            {
                out.bases.extend(
                    self.resolve_class_chain(
                        &callee_file, class_id, Some(callee_id), callee_env, depth + 1,
                    )
                    .into_iter()
                    .flatten(),
                );
            }
            for value in callee_index
                .values
                .returns
                .get(&callee_id)
                .into_iter()
                .flatten()
                .filter(|v| !matches!(v, ValueExpression::Unknown))
            {
                let res =
                    self.resolve_bases(&callee_file, value, Some(callee_id), callee_env, depth + 1);
                out.bases.extend(res.bases);
                out.may_be_undefined |= res.may_be_undefined;
                out.may_be_nullish |= res.may_be_nullish;
            }
        }
        out
    }

    fn resolve_class_chain(
        &self,
        file: &std::path::Path,
        class_id: CallableId,
        active_callee: Option<CallableId>,
        param_env: ParamEnv<'_>,
        depth: usize,
    ) -> Option<Vec<ResolvedBase>> {
        let heritage = self
            .facts
            .get_ts_facts(file)?
            .receiver_dispatch
            .heritage_bases
            .iter()
            .find(|item| item.class_id == class_id)?;
        let mut bases = self
            .resolve_bases(file, &heritage.expression, active_callee, param_env, depth)
            .bases;
        for base in &mut bases {
            base.intermediates
                .push((file.to_path_buf(), heritage.scope.clone(), class_id));
        }
        (!bases.is_empty()).then_some(bases)
    }

    fn resolve_imported_bases(
        &self,
        file: &std::path::Path,
        binding: &IndexedImportedBinding,
        export_name: &str,
        depth: usize,
    ) -> ResolvedBases {
        match self.resolve_imported_export(file, binding, export_name) {
            Some(ExportedCallableResolution::Callable(target_file, _, Some(id))) => ResolvedBases {
                bases: vec![ResolvedBase { anchor: (target_file, id), intermediates: Vec::new() }],
                may_be_undefined: false,
                may_be_nullish: false,
            },
            Some(ExportedCallableResolution::Value(target_file, local)) => self.resolve_named_bases(
                &target_file, &local, (Some(0), u32::MAX, None), None, ParamEnv::EMPTY, depth + 1,
            ),
            _ => ResolvedBases::default(),
        }
    }

    fn resolve_member_bases(
        &self,
        file: &std::path::Path,
        base: &crate::codebase::dependencies::extract::ValueExpression,
        member: &str,
        active_callee: Option<CallableId>,
        param_env: ParamEnv<'_>,
        depth: usize,
    ) -> ResolvedBases {
        let Some(index) = self.indexes.file(self.facts, file) else {
            return ResolvedBases::default();
        };
        match lookup_member_target(&index, base, member) {
            Some(MemberLookup::Namespace(binding, export)) => {
                self.resolve_imported_bases(file, binding, &export, depth)
            }
            Some(MemberLookup::Field(field)) => {
                self.resolve_bases(file, field, active_callee, param_env, depth + 1)
            }
            None => ResolvedBases::default(),
        }
    }
}
