impl<'b> Collector<'b> {
    fn new(
        program: &'b Program<'b>,
        imports: &'b TsDynamoImports,
        bindings: &'b FxHashMap<u32, u32>,
    ) -> Self {
        Self {
            imports,
            bindings,
            types: TypeIndex::new(program, imports, bindings),
            factories: FxHashMap::default(),
            maps: FxHashMap::default(),
            objects: FxHashMap::default(),
            const_inits: FxHashMap::default(),
            classes: FxHashMap::default(),
            class_by_binding: FxHashMap::default(),
            class_instances: FxHashMap::default(),
            class_ref_writes: FxHashMap::default(),
            class_ref_invalidated: FxHashSet::default(),
            loose_private_writes: Vec::new(),
            assigned_values: FxHashMap::default(),
            assigned_factory_returns: FxHashMap::default(),
            obj_method_calls: FxHashMap::default(),
            typed_client_vars: FxHashMap::default(),
            typed_client_maps: FxHashMap::default(),
            typed_client_entries: FxHashMap::default(),
            typed_client_records: FxHashMap::default(),
            typed_client_arrays: FxHashMap::default(),
            local_entries: FxHashMap::default(),
            fn_return_entries: FxHashMap::default(),
            cmd_bindings: FxHashSet::default(),
            map_iter_vars: FxHashMap::default(),
            cast_client_hints: FxHashMap::default(),
            evidenced_client_maps: FxHashSet::default(),
            evidenced_client_bindings: FxHashSet::default(),
            use_targets: Vec::new(),
            call_arg_uses: Vec::new(),
            decl_counts: FxHashMap::default(),
            decl_fn: FxHashMap::default(),
            reassigned: FxHashSet::default(),
            has_unsafe_write: FxHashSet::default(),
            safe_assign_target_spans: FxHashSet::default(),
            captured_mutated: FxHashSet::default(),
            exported: FxHashSet::default(),
            map_safe_ref_spans: FxHashSet::default(),
            obj_safe_ref_spans: FxHashSet::default(),
            ref_spans: Vec::new(),
            fn_stack: vec![0],
            class_ctx_stack: Vec::new(),
            local_assign_ir: vec![FxHashMap::default()],
            next_fn_id: 1,
            in_write_target: false,
            has_eval_or_with: false,
        }
    }

    fn finish(self, escaped: FxHashSet<u32>) -> CollectedCandidates {
        CollectedCandidates {
            factories: self.factories,
            maps: self.maps,
            objects: self.objects,
            const_inits: self.const_inits,
            classes: self.classes,
            class_by_binding: self.class_by_binding,
            class_instances: self.class_instances,
            class_ref_writes: self.class_ref_writes,
            class_ref_invalidated: self.class_ref_invalidated,
            loose_private_writes: self.loose_private_writes,
            assigned_values: self.assigned_values,
            assigned_factory_returns: self.assigned_factory_returns,
            obj_method_calls: self.obj_method_calls,
            typed_client_vars: self.typed_client_vars,
            typed_client_maps: self.typed_client_maps,
            typed_client_entries: self.typed_client_entries,
            typed_client_records: self.typed_client_records,
            typed_client_arrays: self.typed_client_arrays,
            local_entries: self.local_entries,
            fn_return_entries: self.fn_return_entries,
            map_iter_vars: self.map_iter_vars,
            cast_client_hints: self.cast_client_hints,
            evidenced_client_maps: self.evidenced_client_maps,
            evidenced_client_bindings: self.evidenced_client_bindings,
            use_targets: self.use_targets,
            call_arg_uses: self.call_arg_uses,
            decl_counts: self.decl_counts,
            reassigned: self.reassigned,
            has_unsafe_write: self.has_unsafe_write,
            captured_mutated: self.captured_mutated,
            exported: self.exported,
            escaped,
            has_eval_or_with: self.has_eval_or_with,
        }
    }

    fn merge_hint(map: &mut FxHashMap<u32, TypeHint>, bid: u32, hint: TypeHint) {
        if !hint.is_empty() {
            map.entry(bid).or_default().merge(hint);
        }
    }

    fn record_type_hints_for_ty(&mut self, bid: u32, ty: &TSType<'_>) {
        Self::merge_hint(&mut self.typed_client_vars, bid, self.types.is_client_hint(ty));
        Self::merge_hint(&mut self.typed_client_maps, bid, self.types.is_map_hint(ty));
        Self::merge_hint(
            &mut self.typed_client_entries,
            bid,
            self.types.is_entries_hint(ty),
        );
        Self::merge_hint(
            &mut self.typed_client_records,
            bid,
            self.types.is_record_hint(ty),
        );
        Self::merge_hint(
            &mut self.typed_client_arrays,
            bid,
            self.types.is_client_array_hint(ty),
        );
    }

    fn record_var_type_hints(&mut self, decl: &VariableDeclarator<'_>) {
        let Some(ann) = decl.type_annotation.as_ref().map(|a| &a.type_annotation) else {
            return;
        };
        match &decl.id {
            BindingPattern::BindingIdentifier(id) => {
                let bid = self.bid(id.span.start);
                self.record_type_hints_for_ty(bid, ann);
                let hint = self.types.is_client_hint(ann);
                if !hint.is_empty() {
                    if let Some(init) = &decl.init {
                        self.record_hinted_client_use_expr(hint, init);
                    }
                }
            }
            BindingPattern::ObjectPattern(obj) => {
                for prop in &obj.properties {
                    let Some(key) = prop_key_name(&prop.key) else {
                        continue;
                    };
                    let hint = self.types.prop_client_hint(ann, &key);
                    if !hint.is_empty() {
                        if let Some(id) = local_pattern_id(&prop.value) {
                            let b = self.bid(id);
                            Self::merge_hint(&mut self.typed_client_vars, b, hint);
                        }
                    }
                }
            }
            _ => {}
        }
    }
}
