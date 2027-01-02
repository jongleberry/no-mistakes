use super::{push_unread, read_value, AliasKind, Ctx, ReadState};
use crate::integration_tests::runner_config::{read_request_source, with_program};
use crate::integration_tests::test_config::shared;
use crate::integration_tests::test_config::vitest::project_arrays::imports::{
    import_bindings, ImportBinding,
};
use crate::integration_tests::test_config::vitest::project_arrays::objects::pattern_arrays::{
    sources, static_pattern_object, static_property_expression,
};
use crate::integration_tests::test_config::vitest::project_arrays::objects::setup_imports::exported_setup_expression;
use crate::integration_tests::test_config::vitest::project_arrays::{
    config_module, root_spreads, top_level_function_bodies,
};
use oxc_ast::ast::Program;
use oxc_span::GetSpan;
use std::collections::BTreeSet;
use std::path::Path;

pub(super) fn read_imported(
    import: &ImportBinding,
    member: Option<&str>,
    kind: AliasKind,
    parent: &mut Ctx<'_, '_>,
    call_offset: u32,
    state: &mut ReadState<'_>,
) {
    if !read_imported_inner(import, member, kind, parent, state) {
        push_unread(state.unread, parent, call_offset, state.field);
    }
}

fn read_imported_inner(
    import: &ImportBinding,
    member: Option<&str>,
    kind: AliasKind,
    parent: &mut Ctx<'_, '_>,
    state: &mut ReadState<'_>,
) -> bool {
    let Some(path) = parent.resolver.resolve(&import.source, parent.path) else {
        return false;
    };
    if !parent.seen.insert(path.clone()) {
        return false;
    }
    let found = match read_request_source(&path) {
        Err(_) => false,
        Ok(source) => with_program(&path, &source, |program, source| {
            read_exported(
                program,
                source,
                &path,
                (&import.imported, member, kind),
                parent,
                state,
            )
        })
        .unwrap_or(false),
    };
    parent.seen.remove(&path);
    found
}

fn read_exported(
    program: &Program<'_>,
    source: &str,
    path: &Path,
    (exported, member, kind): (&str, Option<&str>, AliasKind),
    parent: &mut Ctx<'_, '_>,
    state: &mut ReadState<'_>,
) -> bool {
    let reassigned = shared::reassigned_program_names(program);
    let bindings = shared::top_level_object_bindings(program);
    let mut local_seen = BTreeSet::new();
    let mut object_seen = BTreeSet::new();
    let mut ctx = Ctx {
        project_base: parent.project_base.clone(),
        test_scope: parent.test_scope,
        source,
        bindings: bindings.clone(),
        module: None,
        functions: top_level_function_bodies(program),
        imports: import_bindings(program),
        resolver: parent.resolver,
        path,
        seen: parent.seen,
        local_seen: &mut local_seen,
        object_seen: &mut object_seen,
        reassigned,
    };
    if let Some(exported_expr) = exported_setup_expression(program, &bindings, exported) {
        if ctx.reassigned.contains(exported) {
            push_unread(state.unread, &ctx, exported_expr.span().start, state.field);
            return true;
        }
        let mut expression = exported_expr;
        if let Some(member_name) = member {
            let mut seen = BTreeSet::new();
            let Some(object) =
                static_pattern_object(expression, &bindings, &ctx.reassigned, &mut seen)
            else {
                push_unread(state.unread, &ctx, exported_expr.span().start, state.field);
                return true;
            };
            let Some(prop) =
                static_property_expression(object, member_name, &bindings, &ctx.reassigned)
            else {
                push_unread(state.unread, &ctx, exported_expr.span().start, state.field);
                return true;
            };
            expression = prop;
        }
        if sources::changed_in_module(program, exported_expr, member, expression, &ctx) {
            push_unread(state.unread, &ctx, expression.span().start, state.field);
            return true;
        }
        let (mut child_sources, mut child_seen) = (Vec::new(), BTreeSet::new());
        let prior_unread = state.unread.len();
        let mut child_state = ReadState {
            field: state.field,
            sources: &mut child_sources,
            seen: &mut child_seen,
            readable: state.readable,
            unread: state.unread,
        };
        read_value(expression, kind, &mut ctx, &mut child_state);
        // A reassigned binding may already have reported the same unreadable export.
        if state.unread.len() == prior_unread && !child_sources.is_empty() {
            let changed = config_module::changed_names(program, &ctx);
            if child_sources
                .iter()
                .any(|source| !source.names.is_disjoint(&changed))
            {
                push_unread(state.unread, &ctx, expression.span().start, state.field);
            }
        }
        return true;
    }
    if let Some(reexport) = root_spreads::sourced_reexport(program, exported)
        .or_else(|| root_spreads::imported_reexport(program, exported))
    {
        if sources::changed_import(program, &reexport, &ctx) {
            return false;
        }
        return read_imported_inner(&reexport, member, kind, &mut ctx, state);
    }
    for star_source in root_spreads::star_barrel_sources(program) {
        let binding = ImportBinding {
            source: star_source.to_string(),
            imported: exported.to_string(),
        };
        if sources::changed_import(program, &binding, &ctx) {
            continue;
        }
        if read_imported_inner(&binding, member, kind, &mut ctx, state) {
            return true;
        }
    }
    false
}
