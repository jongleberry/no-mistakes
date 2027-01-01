type DynamicChainMap = FxHashMap<(std::path::PathBuf, CallableId), Vec<Vec<SubclassEntry>>>;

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
    for path in edge_inputs.graph_files.import_sources(Some(facts)).iter() {
        let bases = facts
            .get_ts_facts(path)
            .map(|f| f.receiver_dispatch.heritage_bases.as_slice())
            .unwrap_or_default();
        for heritage in bases {
            if static_derived.contains(&(path.clone(), heritage.class_id)) {
                continue;
            }
            for mut base in helper
                .resolve_bases(path, &heritage.expression, None, ParamEnv::EMPTY, 0)
                .bases
            {
                base.intermediates
                    .push((path.clone(), heritage.scope.clone(), heritage.class_id));
                let chain = base.intermediates;
                has_cross_file |= chain.iter().any(|(f, _, _)| f != &base.anchor.0);
                chains.entry(base.anchor).or_default().push(chain.clone());
                for idx in 0..chain.len().saturating_sub(1) {
                    let mid = (chain[idx].0.clone(), chain[idx].2);
                    let suffix = chain[idx + 1..].to_vec();
                    has_cross_file |= suffix.iter().any(|(f, _, _)| f != &mid.0);
                    chains.entry(mid).or_default().push(suffix);
                }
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
        param_env: ParamEnv<'_>,
        depth: usize,
    ) -> ResolvedBases {
        use crate::codebase::dependencies::extract::ValueExpression;
        if depth >= MAX_HERITAGE_DEPTH {
            return ResolvedBases::default();
        }
        let mut out = match expression {
            ValueExpression::Undefined => ResolvedBases {
                bases: Vec::new(),
                may_be_undefined: true,
                may_be_nullish: true,
            },
            ValueExpression::Null => ResolvedBases {
                bases: Vec::new(),
                may_be_undefined: false,
                may_be_nullish: true,
            },
            ValueExpression::Named { name, scope, offset, context } => self.resolve_named_bases(
                file, name, (*scope, *offset, *context), active_callee, param_env, depth,
            ),
            ValueExpression::Member(base, member) => {
                self.resolve_member_bases(file, base, member, active_callee, param_env, depth)
            }
            ValueExpression::Call(offset, end) => {
                self.resolve_call_bases(file, *offset, *end, active_callee, param_env, depth)
            }
            ValueExpression::Derived(parts) => {
                let mut combined = ResolvedBases::default();
                for part in parts.iter() {
                    let part = self.resolve_bases(file, part, active_callee, param_env, depth + 1);
                    combined.bases.extend(part.bases);
                    combined.may_be_undefined |= part.may_be_undefined;
                    combined.may_be_nullish |= part.may_be_nullish;
                }
                combined
            }
            ValueExpression::Nullish(left, right) => {
                let mut out = self.resolve_bases(file, left, active_callee, param_env, depth + 1);
                if out.may_be_nullish {
                    out.extend_fallback(
                        self.resolve_bases(file, right, active_callee, param_env, depth + 1),
                    );
                }
                out
            }
            ValueExpression::Default(left, right) => {
                let mut out = self.resolve_bases(file, left, active_callee, param_env, depth + 1);
                if out.may_be_undefined {
                    out.extend_fallback(
                        self.resolve_bases(file, right, active_callee, param_env, depth + 1),
                    );
                }
                out
            }
            _ => ResolvedBases::default(),
        };
        out.bases.sort();
        out.bases.dedup();
        out
    }

    fn resolve_named_bases(
        &self,
        file: &std::path::Path,
        name: &str,
        (scope, offset, context): (Option<usize>, u32, Option<CallableId>),
        active_callee: Option<CallableId>,
        param_env: ParamEnv<'_>,
        depth: usize,
    ) -> ResolvedBases {
        let Some(index) = self.indexes.file(self.facts, file) else {
            return ResolvedBases::default();
        };
        if let Some(scope) = scope {
            if let Some(param) = scoped_name(&index.values.parameters, scope, name) {
                if active_callee != Some(param.owner)
                    || param_env.spread_at.is_some_and(|at| param.index >= at)
                    || !is_live(param.invalidated_at, &param.mutation_contexts, offset, context)
                {
                    return ResolvedBases::default();
                }
                let mut out = param_env.args.get(param.index).cloned().unwrap_or(ResolvedBases {
                    bases: Vec::new(),
                    may_be_undefined: true,
                    may_be_nullish: true,
                });
                if out.may_be_undefined && param.has_default {
                    out.extend_fallback(
                        self.resolve_bases(file, &param.default, active_callee, param_env, depth + 1),
                    );
                }
                return out;
            }
            if let Some(class) = scoped_name(&index.class_bindings, scope, name) {
                if active_callee.is_some()
                    && (scope != 0
                        || !self.static_derived.contains(&(file.to_path_buf(), class.class_id)))
                {
                    if let Some(bases) = self.resolve_class_chain(
                        file, class.class_id, active_callee, param_env, depth + 1,
                    ) {
                        return ResolvedBases { bases, may_be_undefined: false, may_be_nullish: false };
                    }
                }
                return ResolvedBases {
                    bases: vec![ResolvedBase {
                        anchor: (file.to_path_buf(), class.class_id),
                        intermediates: Vec::new(),
                    }],
                    may_be_undefined: false,
                    may_be_nullish: false,
                };
            }
            if let Some(binding) = scoped_name(&index.values.bindings, scope, name) {
                if !binding_is_live(binding, offset, context) {
                    return ResolvedBases::default();
                }
                return self.resolve_bases(file, &binding.value, active_callee, param_env, depth + 1);
            }
        }
        if matches!(scope, None | Some(0)) {
            if let Some(binding) = index.imported.get(name) {
                return self.resolve_imported_bases(file, binding, &binding.imported, depth);
            }
        }
        ResolvedBases::default()
    }
}
