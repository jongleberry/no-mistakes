use oxc_ast::ast::{Expression, Program};
use oxc_ast_visit::Visit;
use oxc_semantic::{Semantic, SemanticBuilder, SymbolId};
use oxc_span::Span;
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};

mod callbacks;
mod calls;
mod import_cache;
mod imported;
mod imported_exports;
mod imported_resolve;
mod known;
mod mount;
use mount::Selection;
pub use mount::{exclude_config_writes, exclude_config_writes_for_keys, MountWrites};
mod primitive;
mod returns;
mod roots;
mod targets;
mod visit;
pub(super) use imported_resolve::ImportContext;
use targets::Target;

#[derive(Debug, Clone, Copy, Eq, PartialEq, Ord, PartialOrd)]
pub(super) enum Mutation {
    Write,
    Call,
}

#[derive(Default)]
pub(super) struct WriteFilter {
    pub(super) lost: Option<Mutation>,
    pub(super) opaque: bool,
    pub(super) invalidated: BTreeMap<String, Mutation>,
}

// Initializers are not reliable spread sources once the binding or its
// properties have been written. Invalidate aliases of the same object too.
pub fn exclude_written<'a>(
    program: &'a Program<'a>,
    bindings: &mut BTreeMap<String, &'a Expression<'a>>,
) {
    filter_writes(program, bindings, false);
}

pub(super) fn filter_writes<'a>(
    program: &'a Program<'a>,
    bindings: &mut BTreeMap<String, &'a Expression<'a>>,
    name_only: bool,
) -> WriteFilter {
    filter_writes_in_file(program, bindings, name_only, None)
}

pub(super) fn filter_writes_in_file<'a>(
    program: &'a Program<'a>,
    bindings: &mut BTreeMap<String, &'a Expression<'a>>,
    name_only: bool,
    imports: Option<ImportContext<'_>>,
) -> WriteFilter {
    filter_bindings(program, bindings, name_only, None, imports, |_, _| true)
}

// Even "workers" may be a profile name, so preserve the key selected by the caller.
pub fn exclude_written_profiles<'a>(
    member: &str,
    program: &'a Program<'a>,
    bindings: &mut BTreeMap<String, &'a Expression<'a>>,
) {
    let profile = Some(Selection::Profile(member));
    filter_bindings(program, bindings, false, profile, None, |_, _| true);
}

pub(super) fn filter_bindings<'a>(
    program: &'a Program<'a>,
    bindings: &mut BTreeMap<String, &'a Expression<'a>>,
    name_only: bool,
    selection: Option<Selection<'_>>,
    imports: Option<ImportContext<'_>>,
    should_remove: impl Fn(&str, bool) -> bool,
) -> WriteFilter {
    if bindings.is_empty()
        && !matches!(selection, Some(Selection::Mount(_)))
        && !matches!(
            super::ast_nav::export_expression(program).map(Expression::get_inner_expression),
            Some(Expression::CallExpression(_))
        )
    {
        return WriteFilter::default();
    }
    let semantic = SemanticBuilder::new()
        .with_build_nodes(true)
        .build(program)
        .semantic;
    let scope = semantic.scoping();
    let (profile, next_mount) = mount::split(selection);
    let mut writes = Writes {
        semantic: &semantic,
        invalid: BTreeMap::new(),
        name_only,
        strict_all: false,
        next_mount,
        pending: Vec::new(),
        aliases: BTreeMap::new(),
        maps: Default::default(),
        imports,
        depth: 0,
        import_cache: Default::default(),
        confined_span: None,
        active_returns: RefCell::new(BTreeSet::new()),
        generator_reads: Vec::new(),
    };
    writes.visit_program(program);
    let exported =
        super::ast_nav::default_export_object(program, bindings).map(|(object, _)| object.span);
    writes.invalidate(profile);
    for symbol in scope.iter_bindings_in(scope.root_scope_id()) {
        // Bare var and type declarations do not change the runtime value.
        let mut initialized = false;
        if scope.symbol_redeclarations(symbol).iter().any(|decl| {
            if !decl.flags.is_value() {
                return false;
            }
            match semantic.nodes().kind(decl.declaration) {
                oxc_ast::AstKind::VariableDeclarator(var) => {
                    // Loop heads assign on each iteration without an initializer.
                    use oxc_span::GetSpan;
                    let head = match semantic.nodes().ancestor_kinds(decl.declaration).nth(1) {
                        Some(oxc_ast::AstKind::ForOfStatement(stmt)) => Some(stmt.left.span()),
                        Some(oxc_ast::AstKind::ForInStatement(stmt)) => Some(stmt.left.span()),
                        _ => None,
                    };
                    head.is_some_and(|span| span.contains_inclusive(var.span))
                        || (var.init.is_some() && std::mem::replace(&mut initialized, true))
                }
                _ => true,
            }
        }) {
            writes.invalid.insert(symbol, Mutation::Write);
        }
    }
    writes.check_generator_reads(profile);
    writes.project_mount_writes();
    let opaque = super::ast_nav::export_value(program, bindings, |call| {
        writes.config_wrapper(call.callee.get_inner_expression())
    })
    .is_some_and(|(_, uncertain)| uncertain);

    // Remove writes before possible mutations so an unrelated call cannot
    // take credit for invalidating the exported object.
    let (mut lost, mut invalidated) = (None, BTreeMap::new());
    for cause in [Mutation::Write, Mutation::Call] {
        let count = bindings.len();
        for symbol in scope.iter_bindings_in(scope.root_scope_id()) {
            let name = scope.symbol_name(symbol);
            if writes.invalid.get(&symbol) == Some(&cause)
                && should_remove(name, cause == Mutation::Write)
                && bindings.remove(name).is_some()
            {
                invalidated.entry(name.to_string()).or_insert(cause);
            }
        }
        if lost.is_none()
            && bindings.len() != count
            && exported.is_some()
            && super::ast_nav::default_export_object(program, bindings).is_none()
        {
            lost = Some(cause);
        }
    }
    WriteFilter {
        lost,
        opaque,
        invalidated,
    }
}

struct Writes<'s, 'a> {
    semantic: &'s Semantic<'a>,
    invalid: BTreeMap<SymbolId, Mutation>,
    pending: Vec<(Target, Mutation)>,
    aliases: BTreeMap<SymbolId, Vec<Target>>,
    maps: std::collections::BTreeSet<(SymbolId, String)>,
    generator_reads: Vec<(oxc_span::Span, String, Target)>,
    name_only: bool,
    strict_all: bool,
    next_mount: Option<&'s mut MountWrites>,
    imports: Option<ImportContext<'s>>,
    depth: usize,
    import_cache: import_cache::ImportCache,
    confined_span: Option<Span>,
    active_returns: RefCell<BTreeSet<Span>>,
}

#[cfg(test)]
mod primitive_tests;

#[cfg(test)]
mod tests;
