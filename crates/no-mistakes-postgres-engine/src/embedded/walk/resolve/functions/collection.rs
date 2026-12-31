use super::collect::collect_named_functions;
use super::{
    bodies, parameter, programs, resolve_named, template_helpers, Callables, FxHashMap, HashMap,
    LocalFunctions, Program, ReassignedNames, Resolvable, TagShadows, TrustedSqlTag,
    MAX_RESOLVE_DEPTH,
};
pub(super) fn collect(
    program: &Program<'_>,
    source: &str,
    trusted_sql_tags: &[TrustedSqlTag],
    raw_sql_tags: &[TrustedSqlTag],
) -> LocalFunctions {
    let mut raw: HashMap<&str, Resolvable<'_>> = HashMap::new();
    for statement in &program.body {
        collect_named_functions(statement, &mut raw);
    }
    let declared_elsewhere = bodies::collect(program);
    let reassigned = ReassignedNames::collect(program);
    raw.retain(|name, _| !reassigned.contains(name));
    let set_safe = crate::embedded::walk::guarded_sql::intrinsic_safe(program);
    let guarded_identifiers = raw
        .iter()
        .filter(|_| set_safe)
        .filter(|(_, function)| {
            !crate::embedded::walk::guarded_sql::shadows_set(function.params, function.body)
        })
        .filter_map(|(name, function)| {
            crate::embedded::walk::guarded_sql::GuardedCase::returned_values(
                function.params,
                function.body,
            )
            .map(|values| (name.to_string(), values))
        })
        .collect();
    let sql_statement_types = crate::embedded::bindings::sql_statement_type_bindings(program);
    let tag_shadows = TagShadows::collect(
        program,
        trusted_sql_tags,
        raw_sql_tags,
        &sql_statement_types,
        // A call can mutate an awaited result before a member read
        // without any explicit property assignment in the caller.
        (reassigned.member_write && reassigned.read_argument)
            || (reassigned.awaited && (reassigned.member_argument || reassigned.identifiers >= 2)),
    );
    let templates = template_helpers(program, source, &reassigned);
    let (mut programs, silent) = programs::lower_all(
        program,
        source,
        &raw,
        &tag_shadows,
        &reassigned,
        &sql_statement_types,
    );
    super::frozen::install(program, source, &raw, &mut programs);
    let mut records = FxHashMap::default();
    let mut resolved = FxHashMap::default();
    let mut parameter_builders = HashMap::new();
    for name in raw.keys().copied() {
        let mut resolving = Vec::new();
        if let Some(value) = resolve_named(
            name,
            source,
            MAX_RESOLVE_DEPTH,
            &Callables {
                raw: &raw,
                templates: &templates,
            },
            &mut resolving,
            &tag_shadows,
        ) {
            match value {
                super::Returned::Sql(sql) => {
                    resolved.insert(name.to_string(), sql);
                }
                super::Returned::Record(fields) => {
                    records.insert(name.to_string(), fields);
                }
            }
        }
        if let Some(builder) = parameter::summarize(
            raw[name].params,
            raw[name].body,
            &sql_statement_types,
            &tag_shadows,
            source,
        ) {
            parameter_builders.insert(name.to_string(), builder);
        }
    }
    LocalFunctions {
        projected: Default::default(),
        facts: std::sync::Arc::new(super::FunctionFacts {
            returned_factories: raw
                .iter()
                .filter_map(|(name, function)| {
                    returned_factory(function).map(|factory| (name.to_string(), factory))
                })
                .collect(),
            records,
            resolved,
            guarded_identifiers,
            templates,
            parameter_builders,
            tag_shadows,
            declared_elsewhere,
        }),
        programs,
        silent,
        joins: Default::default(),
    }
}

// Only an unreassigned module helper with one unconditional return can
// transfer the factory's identity. Parameters could shadow its import.
fn returned_factory(function: &Resolvable<'_>) -> Option<String> {
    use oxc_ast::ast::{Expression, Statement};
    if !function.params.items.is_empty() || function.params.rest.is_some() {
        return None;
    }
    let [Statement::ReturnStatement(ret)] = function.body.statements.as_slice() else {
        return None;
    };
    let Expression::CallExpression(call) = super::unwrap_ts_wrappers(ret.argument.as_ref()?) else {
        return None;
    };
    let Expression::Identifier(id) = super::unwrap_ts_wrappers(&call.callee) else {
        return None;
    };
    Some(id.name.to_string())
}
