impl RecursionCollector {
    fn param_map(params: &FormalParameters<'_>) -> FxHashMap<String, usize> {
        let mut map = fx_map();
        for (index, param) in params.items.iter().enumerate() {
            if let Some(name) = binding_identifier_name(&param.pattern) {
                map.insert(name.to_string(), index);
            }
        }
        map
    }

    fn enter_owner<'a>(
        &mut self,
        id: CallableId,
        span: oxc_span::Span,
        params: &FormalParameters<'a>,
        generator: bool,
        stmts: &[Statement<'a>],
    ) {
        let param_map = Self::param_map(params);

        let reassigned = collect_reassigned(params, stmts, &param_map);
        if !generator {
            if let Some((offset, counter)) =
                recursion_counter(stmts, params, &param_map, &reassigned)
            {
                self.facts.counters.insert(offset, counter);
            }
        }
        detect_recursive_capped_cursor(
            stmts,
            &param_map,
            &reassigned,
            &mut self.facts.recursive_capped_cursor_calls,
        );
        let saved_owner = self.owner.replace(OwnerFrame {
            id,
            span: (params.span.start, span.end),
            params: param_map,
            reassigned,
        });
        let saved_guards = std::mem::take(&mut self.guards);
        for stmt in stmts {
            if let Statement::IfStatement(test) = stmt {
                if test.alternate.is_none() && stmt_always_exits(&test.consequent) {
                    let span = test.consequent.span();
                    self.facts
                        .early_return_spans
                        .entry(id)
                        .or_default()
                        .push((span.start, span.end));
                }
            }
        }
        let exits = self.exits;
        self.visit_formal_parameters(params);
        // Calling a generator creates an iterator. Only iteration enters its body.
        if generator {
            self.guards.push(None);
        }
        self.visit_statements_with_guards(stmts);
        self.exits = exits;
        self.owner = saved_owner;
        self.guards = saved_guards;
    }

    fn visit_statements_with_guards(&mut self, stmts: &[Statement<'_>]) {
        let saved = self.guards.len();
        for stmt in stmts {
            let exits = self.exits;
            self.visit_statement(stmt);
            // Even a nested exit can prevent the next call. Only the direct
            // returning arms recorded above qualify for a quiet pass.
            if self.exits != exits {
                self.guards.push(None);
            }
        }
        self.guards.truncate(saved);
    }
}
