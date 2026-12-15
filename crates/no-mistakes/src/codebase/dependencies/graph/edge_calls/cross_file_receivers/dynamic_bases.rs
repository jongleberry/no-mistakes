type DynamicChainMap = FxHashMap<(std::path::PathBuf, CallableId), Vec<Vec<SubclassEntry>>>;

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
struct ResolvedBase {
    anchor: (std::path::PathBuf, CallableId),
    intermediates: Vec<SubclassEntry>,
}

const MAX_HERITAGE_DEPTH: usize = 16;

struct HeritageResolver<'a, 'b> {
    edge_inputs: &'a GraphEdgeBuildInputs<'b>,
    facts: &'a dyn TsFactLookup,
    resolver: &'a dyn ImportResolution,
    indexes: &'a CallableResolutionIndexes,
    static_derived: &'a FxHashSet<(std::path::PathBuf, CallableId)>,
}

fn collect_dynamic_chains(
    edge_inputs: &GraphEdgeBuildInputs<'_>,
    facts: &dyn TsFactLookup,
    resolver: &dyn ImportResolution,
    indexes: &CallableResolutionIndexes,
    static_derived: &FxHashSet<(std::path::PathBuf, CallableId)>,
) -> (DynamicChainMap, bool) {
    let helper = HeritageResolver { edge_inputs, facts, resolver, indexes, static_derived };
    let mut chains: DynamicChainMap = fx_map();
    let mut has_cross_file = false;
    for path in edge_inputs.graph_files.indexable() {
        let bases = facts
            .get_ts_facts(path)
            .map(|f| f.receiver_dispatch.heritage_bases.as_slice())
            .unwrap_or_default();
        for heritage in bases {
            if static_derived.contains(&(path.clone(), heritage.class_id)) {
                continue;
            }
            for mut base in helper.resolve_bases(path, &heritage.expression, None, &[], 0) {
                base.intermediates
                    .push((path.clone(), heritage.scope.clone(), heritage.class_id));
                has_cross_file |= base.intermediates.iter().any(|(f, _, _)| f != &base.anchor.0);
                chains.entry(base.anchor).or_default().push(base.intermediates);
            }
        }
    }
    for list in chains.values_mut() {
        list.sort();
        list.dedup();
    }
    (chains, has_cross_file)
}

impl HeritageResolver<'_, '_> {
    fn resolve_bases(
        &self,
        file: &std::path::Path,
        expression: &crate::codebase::dependencies::extract::ValueExpression,
        active_callee: Option<CallableId>,
        param_env: &[Vec<ResolvedBase>],
        depth: usize,
    ) -> Vec<ResolvedBase> {
        use crate::codebase::dependencies::extract::ValueExpression;
        if depth >= MAX_HERITAGE_DEPTH {
            return Vec::new();
        }
        let mut out = match expression {
            ValueExpression::Named { name, scope, .. } => {
                self.resolve_named_bases(file, name, *scope, active_callee, param_env, depth)
            }
            ValueExpression::Member(base, member) => {
                self.resolve_member_bases(file, base, member, active_callee, param_env, depth)
            }
            ValueExpression::Call(offset, end) => {
                self.resolve_call_bases(file, *offset, *end, active_callee, param_env, depth)
            }
            ValueExpression::Derived(parts) => parts
                .iter()
                .flat_map(|part| self.resolve_bases(file, part, active_callee, param_env, depth + 1))
                .collect(),
            ValueExpression::Nullish(left, right) | ValueExpression::Default(left, right) => {
                let mut results = self.resolve_bases(file, left, active_callee, param_env, depth + 1);
                results.extend(self.resolve_bases(file, right, active_callee, param_env, depth + 1));
                results
            }
            _ => Vec::new(),
        };
        out.sort();
        out.dedup();
        out
    }

    fn resolve_named_bases(
        &self,
        file: &std::path::Path,
        name: &str,
        scope: Option<usize>,
        active_callee: Option<CallableId>,
        param_env: &[Vec<ResolvedBase>],
        depth: usize,
    ) -> Vec<ResolvedBase> {
        let Some(index) = self.indexes.file(self.facts, file) else { return Vec::new() };
        if let Some(scope) = scope {
            if let Some(param) = scoped_name(&index.values.parameters, scope, name) {
                if active_callee != Some(param.owner) {
                    return Vec::new();
                }
                let supplied = param_env.get(param.index).cloned().unwrap_or_default();
                return if supplied.is_empty() {
                    self.resolve_bases(file, &param.default, active_callee, param_env, depth + 1)
                } else {
                    supplied
                };
            }
            if let Some(class) = scoped_name(&index.class_bindings, scope, name) {
                if active_callee.is_some()
                    && !self.static_derived.contains(&(file.to_path_buf(), class.class_id))
                {
                    if let Some(bases) = self.resolve_class_chain(
                        file, class.class_id, active_callee, param_env, depth + 1,
                    ) {
                        return bases;
                    }
                }
                return vec![ResolvedBase {
                    anchor: (file.to_path_buf(), class.class_id),
                    intermediates: Vec::new(),
                }];
            }
            if let Some(binding) = scoped_name(&index.values.bindings, scope, name) {
                return self.resolve_bases(file, &binding.value, active_callee, param_env, depth + 1);
            }
        }
        if matches!(scope, None | Some(0)) {
            if let Some(binding) = index.imported.get(name) {
                return self.resolve_imported_bases(file, binding, &binding.imported, depth);
            }
        }
        Vec::new()
    }

    fn resolve_call_bases(
        &self,
        file: &std::path::Path,
        offset: u32,
        end: u32,
        active_callee: Option<CallableId>,
        param_env: &[Vec<ResolvedBase>],
        depth: usize,
    ) -> Vec<ResolvedBase> {
        use crate::codebase::dependencies::extract::ValueExpression;
        let Some(index) = self.indexes.file(self.facts, file) else { return Vec::new() };
        let Some(call) = index.values.calls.get(&(offset, end)) else { return Vec::new() };
        let callees = self.resolve_callees(file, &call.callee, depth + 1);
        if callees.is_empty() {
            return Vec::new();
        }
        let arg_envs: Vec<Vec<ResolvedBase>> = call
            .arguments
            .iter()
            .map(|arg| self.resolve_bases(file, arg, active_callee, param_env, depth + 1))
            .collect();
        let mut out = Vec::new();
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
                out.extend(
                    self.resolve_class_chain(&callee_file, class_id, Some(callee_id), &arg_envs, depth + 1)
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
                out.extend(self.resolve_bases(
                    &callee_file, value, Some(callee_id), &arg_envs, depth + 1,
                ));
            }
        }
        out
    }
}
