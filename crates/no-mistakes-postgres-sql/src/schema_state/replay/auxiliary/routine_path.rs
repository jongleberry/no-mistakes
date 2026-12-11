pub(super) fn routine_depends_on_search_path(
    target: &crate::schema_state::SqlSchemaFunctionRef,
) -> bool {
    super::super::scope::unqualified(&target.name)
        || arguments_use_search_path(target.argument_types.as_deref())
}

pub(super) fn arguments_use_search_path(argument_types: Option<&[String]>) -> bool {
    argument_types
        .unwrap_or_default()
        .iter()
        .any(|ty| super::type_uses_search_path(ty))
}
