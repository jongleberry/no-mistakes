struct PassThroughCtx<'a> {
    params: &'a [super::collect::FactoryParam],
    param_map: FxHashMap<u32, usize>,
    rest_param: Option<&'a (usize, u32, TypeHint)>,
}

#[derive(Default)]
struct PassThroughAcc {
    indices: Vec<usize>,
    rest_from: Option<usize>,
    unproven: bool,
    seen: FxHashSet<u32>,
}

impl Resolver {
    fn resolve_passthrough(
        &mut self,
        bid: u32,
        return_exprs: &[ClientIr],
    ) -> Option<(Vec<usize>, Option<usize>, bool)> {
        let (params, rest_param) = {
            let decl = self.data.factories.get(&bid)?;
            (decl.params.clone(), decl.rest_param.clone())
        };
        let param_map: FxHashMap<u32, usize> = params
            .iter()
            .enumerate()
            .filter(|(_, p)| p.binding != u32::MAX)
            .map(|(i, p)| (p.binding, i))
            .collect();
        let ctx = PassThroughCtx {
            params: &params,
            param_map,
            rest_param: rest_param.as_ref(),
        };
        let mut acc = PassThroughAcc::default();
        for expr in return_exprs {
            self.walk_passthrough_ir(expr, &ctx, &mut acc, 0);
        }
        acc.indices.sort_unstable();
        acc.indices.dedup();
        if acc.unproven || !acc.indices.is_empty() || acc.rest_from.is_some() {
            Some((acc.indices, acc.rest_from, acc.unproven))
        } else {
            None
        }
    }

    fn walk_passthrough_ident(
        &mut self,
        b: u32,
        ctx: &PassThroughCtx<'_>,
        acc: &mut PassThroughAcc,
        depth: usize,
    ) {
        if let Some(&idx) = ctx.param_map.get(&b) {
            acc.indices.push(idx);
            let p = &ctx.params[idx];
            if self.hint_is_client(&p.type_hint)
                || p.default_val
                    .as_ref()
                    .is_some_and(|d| self.ir_may_hold_client_evidence(d))
            {
                acc.unproven = true;
            }
            return;
        }
        if let Some((rest_idx, rest_bid, rest_hint)) = ctx.rest_param {
            if b == *rest_bid {
                acc.rest_from = Some(acc.rest_from.map_or(*rest_idx, |prev| prev.min(*rest_idx)));
                if self.hint_is_client(rest_hint) {
                    acc.unproven = true;
                }
                return;
            }
        }
        if self
            .data
            .typed_client_vars
            .get(&b)
            .cloned()
            .is_some_and(|h| self.hint_is_client(&h))
        {
            acc.unproven = true;
            return;
        }
        if acc.seen.insert(b) {
            let local_init = self.data.const_inits.get(&b).map(|c| c.value.clone());
            let assigned = self
                .data
                .assigned_values
                .get(&b)
                .cloned()
                .unwrap_or_default();
            for next in local_init
                .into_iter()
                .chain(assigned.into_iter().map(|(ir, _)| ir))
            {
                self.walk_passthrough_ir(&next, ctx, acc, depth + 1);
            }
        }
    }

    fn walk_passthrough_ir(
        &mut self,
        ir: &ClientIr,
        ctx: &PassThroughCtx<'_>,
        acc: &mut PassThroughAcc,
        depth: usize,
    ) {
        if depth >= 8 {
            return;
        }
        match ir {
            ClientIr::Ident(b) => self.walk_passthrough_ident(*b, ctx, acc, depth),
            ClientIr::Member { obj, .. } => {
                if let (Some((rest_idx, rest_bid, rest_hint)), ClientIr::Ident(b)) =
                    (ctx.rest_param, obj.as_ref())
                {
                    if b == rest_bid {
                        acc.rest_from =
                            Some(acc.rest_from.map_or(*rest_idx, |prev| prev.min(*rest_idx)));
                        if self.hint_is_client(rest_hint) {
                            acc.unproven = true;
                        }
                    }
                }
            }
            ClientIr::NonNull(i)
            | ClientIr::Await(i)
            | ClientIr::And(i)
            | ClientIr::CastClient(i, _)
            | ClientIr::Spread(i) => self.walk_passthrough_ir(i, ctx, acc, depth + 1),
            ClientIr::Cond(a, b) | ClientIr::Coalesce(a, b) => {
                self.walk_passthrough_ir(a, ctx, acc, depth + 1);
                self.walk_passthrough_ir(b, ctx, acc, depth + 1);
            }
            ClientIr::CallIdent { callee, args, .. } => {
                if let Some(ResolvedBinding::PassThroughFactory {
                    param_indices,
                    rest_from,
                }) = self.resolve(*callee)
                {
                    for (i, arg) in args.iter().enumerate() {
                        if param_indices.contains(&i) || rest_from.is_some_and(|s| i >= s) {
                            self.walk_passthrough_ir(arg, ctx, acc, depth + 1);
                        }
                    }
                }
            }
            _ => {}
        }
    }
}
