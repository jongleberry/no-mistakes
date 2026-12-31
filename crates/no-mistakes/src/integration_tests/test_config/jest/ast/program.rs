use super::{
    assign, assignments, factory, factory_call, parse_object_options,
    record_unresolved_jest_config, setup, shared, written, BTreeSet, JestRawOptions, Program,
    Result, Scope,
};

pub(in super::super) fn parse_program_options(
    program: &Program<'_>,
    source: &str,
    path: &std::path::Path,
    input: &crate::integration_tests::project_config::ConfigProjectInput<'_>,
) -> Result<JestRawOptions> {
    let mut scope = Scope::new(program, path, input.resolver, &BTreeSet::new());
    scope.at_root = path.parent() == Some(input.root);
    let mut bindings = shared::top_level_object_bindings(program);
    let assigned = assign::parse_exported_assign(program, &bindings, source, &scope)?;
    let parsed = match assigned {
        Some(options) => Some(options),
        None => factory_call::parse_exported_factory_call(program, &bindings, source, &scope)?,
    };
    let (found, body) = if parsed.is_some() {
        (None, None)
    } else {
        factory::config(program, &mut bindings, &mut scope.callback)
    };
    let missing = parsed.is_none() && found.is_none();
    let mut options = match (parsed, found) {
        (Some(options), _) => options,
        (_, Some(object)) => parse_object_options(object, &bindings, source, &scope)?,
        _ => {
            record_unresolved_jest_config(path, 1);
            let mut options = JestRawOptions::default();
            if let Some(value) = body.and_then(factory::last_return) {
                setup::factory_input(value, &bindings, source, path, &mut options);
            }
            options
        }
    };
    if let Some(object) = found.filter(|_| options.mapper_unread && body.is_none()) {
        super::mapper::recover(program, object, &bindings, source, &scope, &mut options);
    }
    let names = assignments::exported_names(program, &bindings);
    let changed =
        assignments::apply(program, &names, &bindings, source, &scope, &mut options)?.is_some();
    if let (Some(body), Some(object)) = (body, found) {
        let changed = factory::changed(program, body, &bindings);
        factory::lists::apply(body, object, &bindings, source, path, &mut options, changed);
    }
    if let Some(object) = found {
        setup::module_writes(program, object, &bindings, source, path, &mut options);
    }
    options.partly_read |= changed || missing;
    if options.partly_read || written::merges_objects(program, &bindings) {
        let written = written::options(program, &names, &bindings, source, &scope, &options)?;
        options.written = Some(Box::new(written));
    }
    Ok(options)
}
