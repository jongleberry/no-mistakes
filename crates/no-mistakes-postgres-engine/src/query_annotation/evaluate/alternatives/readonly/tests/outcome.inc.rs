pub(super) fn assert_outcome<F: Fn(&str, &Path) -> Option<PathBuf>>(
    evaluator: &mut Evaluator<'_, F>,
    path: &Path,
    root: Environment,
    arms: &[Expr],
    expected: Option<Value>,
    depth: u8,
) {
    macro_rules! unchanged {
        ($($field:ident),+ $(,)?) => {{
            $(let $field = evaluator.$field.clone();)+
            let result = evaluator.readonly_alternatives(arms, path, &root, depth, true);
            assert!(result == expected);
            $(assert!(evaluator.$field == $field, "{} changed during a read", stringify!($field));)+
        }};
    }
    unchanged!(
        scopes,
        modules,
        events,
        next_builder,
        argument_objects,
        argument_extra_slots,
        invalidated_builders,
        builder_updates,
        captured_bindings,
        captured_binding_readers,
        active_callback_functions,
        active_callback_executions,
        mapped_arguments,
        mapped_argument_owners,
        mapped_parameter_indices,
        deleted_argument_slots,
        definite_deleted_argument_slots,
        disconnected_argument_slots,
        recreated_argument_slots,
        untrusted_array_intrinsics,
        fresh_mapped_parameters,
        fresh_mapped_argument_bindings
    );
}
