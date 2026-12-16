use super::{
    expand_ast_node, push_bounded, report_budget, ArgValue, DockerfileState, ExpandError, Node,
    ScanCtx, MAX_SCOPE_BYTES,
};
impl DockerfileState {
    pub(super) fn exhaust_arg_budget(&mut self, line: usize, ctx: &mut ScanCtx<'_>) {
        self.arg_budget_exceeded = true;
        self.global_args.clear();
        self.scope_bytes = 0;
        report_budget(line, "Dockerfile `ARG` expansion", ctx);
    }

    pub(super) fn handle_arg(&mut self, node: Node<'_>, ctx: &mut ScanCtx<'_>) {
        let mut cursor = node.walk();
        for pair in node.named_children(&mut cursor) {
            if pair.kind() == "arg_pair" && !self.arg_budget_exceeded {
                self.handle_arg_pair(pair, ctx);
            }
        }
    }

    fn handle_arg_pair(&mut self, pair: Node<'_>, ctx: &mut ScanCtx<'_>) {
        let Some(name_node) = pair.child_by_field_name("name") else {
            return;
        };
        let name = ctx.source[name_node.byte_range()].to_owned();
        let line = pair.start_position().row + 1;
        let mut cursor = pair.walk();
        let defaults: Vec<_> = pair
            .children_by_field_name("default", &mut cursor)
            .collect();
        let value = if defaults.is_empty() {
            let has_eq = pair
                .children(&mut pair.walk())
                .any(|ch| !ch.is_named() && &ctx.source[ch.byte_range()] == "=");
            if has_eq {
                ArgValue::Known(String::new())
            } else {
                self.global_args
                    .get(&name)
                    .cloned()
                    .unwrap_or(ArgValue::Unset)
            }
        } else {
            let mut out = String::new();
            let res = defaults.into_iter().try_for_each(|node| {
                expand_ast_node(node, ctx.source, &self.global_args, None)
                    .and_then(|s| push_bounded(&mut out, &s))
            });
            match res {
                Ok(()) => ArgValue::Known(out),
                Err(ExpandError::BudgetExceeded) => return self.exhaust_arg_budget(line, ctx),
                Err(ExpandError::Unresolved(var)) => ArgValue::Unresolved(var),
            }
        };
        let added = value.byte_len();
        let replaced = self.global_args.get(&name).map_or(0, ArgValue::byte_len);
        let next_bytes = self
            .scope_bytes
            .saturating_sub(replaced)
            .saturating_add(added);
        if next_bytes > MAX_SCOPE_BYTES {
            return self.exhaust_arg_budget(line, ctx);
        }
        self.scope_bytes = next_bytes;
        self.global_args.insert(name, value);
    }
}
