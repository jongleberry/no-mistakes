use super::super::{bindings::Bindings, drop_repeated_unverified, Collector};
use super::{project_list::ProjectList, ReadConstants};
use crate::test_module::Runner;
use crate::test_reliability::{
    playwright_provenance::ImportRef, ExportedProjectList, ExportedProjectLists, SourceDemand,
};
use no_mistakes_ts_facts::{ast::module_export_name, syntax_helpers::unwrap_ts_wrappers};
use oxc_ast::ast::{Declaration, Expression, ModuleExportName, Program, Statement};
use oxc_semantic::{Semantic, SymbolId};

mod changed;
mod detect;
mod values;
pub use detect::has_local_project_list_exports;

/// Collects project lists, objects, identity functions and aliases from a module.
pub fn collect_exported_project_lists<'a>(
    source: &str,
    program: &'a Program<'a>,
    semantic: &Semantic<'a>,
) -> ExportedProjectLists {
    let mut collector = Collector {
        bindings: Bindings::new(program, semantic, false, true),
        demand: SourceDemand::default(),
        line_starts: std::iter::once(0)
            .chain(source.match_indices('\n').map(|(o, _)| o + 1))
            .collect(),
        locations: Vec::new(),
        read_constants: ReadConstants::default(),
    };
    collector.read_constants.include_post_writes.set(true);
    let mut result = ExportedProjectLists::default();
    let mut last_cjs = None;
    for statement in &program.body {
        match statement {
            Statement::ExportDeclaration(e) => {
                if let Declaration::FunctionDeclaration(f) = &e.declaration {
                    if let Some(name) = f.name() {
                        values::function(&collector, &mut result, name.as_str(), f);
                    }
                } else {
                    collect_var_export(&mut collector, &mut result, &e.declaration);
                }
            }
            Statement::ExportNamedDeclaration(e) if !e.export_kind.is_type() => {
                collect_named_exports(&mut collector, &mut result, &e.specifiers);
            }
            Statement::ExportDefaultDeclaration(e) => {
                if let oxc_ast::ast::ExportDefaultDeclarationKind::FunctionDeclaration(f) =
                    &e.declaration
                {
                    values::function(&collector, &mut result, "default", f);
                } else if let Some(expr) = e.declaration.as_expression() {
                    record_expr(&mut collector, &mut result, "default", expr);
                }
            }
            Statement::TSExportAssignment(e) => {
                record_expr(&mut collector, &mut result, "default", &e.expression);
            }
            Statement::ExpressionStatement(s) => {
                if let Some((span, expr)) = collector.commonjs_export(&s.expression) {
                    last_cjs = Some((span, expr));
                }
            }
            _ => {}
        }
    }
    if let Some((span, expr)) = last_cjs {
        if collector
            .commonjs_export_writes(span, expr, false)
            .is_empty()
        {
            record_expr(&mut collector, &mut result, "default", expr);
        }
    }
    changed::collect_changed_imports(&collector, program, &mut result);
    result
}

fn collect_named_exports<'ast>(
    collector: &mut Collector<'_, 'ast>,
    result: &mut ExportedProjectLists,
    specifiers: &'ast [oxc_ast::ast::ExportSpecifier<'ast>],
) {
    for spec in specifiers {
        if spec.export_kind.is_type() {
            continue;
        }
        let ModuleExportName::IdentifierReference(local) = &spec.local else {
            continue;
        };
        let exported = module_export_name(&spec.exported);
        if let Some(init) = collector.bindings.constant_initializer(local) {
            if !collector.is_changed(local) {
                record_expr(collector, result, &exported, init);
            }
        } else if !collector
            .bindings
            .symbol(local)
            .is_some_and(|s| collector.is_imported_list_changed(s))
        {
            if let Some(origin) = collector.trace_name(local, Vec::new()) {
                insert_alias(result, &exported, origin);
            }
        }
    }
}

fn collect_var_export<'ast>(
    collector: &mut Collector<'_, 'ast>,
    result: &mut ExportedProjectLists,
    declaration: &'ast Declaration<'ast>,
) {
    let Declaration::VariableDeclaration(decl) = declaration else {
        return;
    };
    if !decl.kind.is_const() {
        return;
    }
    for binding in &decl.declarations {
        if let (Some(ident), Some(init)) = (binding.id.get_binding_identifier(), &binding.init) {
            if ident
                .symbol_id
                .get()
                .is_some_and(|s| !collector.is_symbol_changed(s))
            {
                record_expr(collector, result, ident.name.as_str(), init);
            }
        }
    }
}

fn record_expr<'ast>(
    collector: &mut Collector<'_, 'ast>,
    result: &mut ExportedProjectLists,
    exported_name: &str,
    expr: &'ast Expression<'ast>,
) {
    if is_const_list_expr(collector, expr, &mut Vec::new()) {
        collector.locations.clear();
        let vitest_list = ProjectList::read(collector, expr, Runner::Vitest);
        collector.vitest_projects(vitest_list);
        drop_repeated_unverified(&mut collector.locations, 0);
        let vitest = std::mem::take(&mut collector.locations);
        let pw_list = ProjectList::read(collector, expr, Runner::Playwright);
        collector.playwright_project_list(pw_list);
        drop_repeated_unverified(&mut collector.locations, 0);
        let playwright = std::mem::take(&mut collector.locations);
        result.lists.insert(
            exported_name.to_owned(),
            ExportedProjectList { vitest, playwright },
        );
    } else if !collector.reads_changed(expr)
        && values::record(collector, result, exported_name, expr)
    {
    } else if !collector.reads_imported_list_changed(expr) {
        if let Some(origin) = collector.origin(expr) {
            insert_alias(result, exported_name, origin);
        }
    }
}

fn insert_alias(result: &mut ExportedProjectLists, name: &str, origin: super::origins::Origin) {
    if !origin.namespace && origin.names.len() <= 1 {
        let exported = origin.names.first().map_or("default", String::as_str);
        result
            .aliases
            .insert(name.to_owned(), ImportRef::new(&origin.module, exported));
    }
}

fn is_const_list_expr<'ast>(
    collector: &Collector<'_, 'ast>,
    expr: &'ast Expression<'ast>,
    visiting: &mut Vec<SymbolId>,
) -> bool {
    match unwrap_ts_wrappers(expr) {
        Expression::ArrayExpression(_) => true,
        Expression::ConditionalExpression(c) => {
            is_const_list_expr(collector, &c.consequent, visiting)
                && is_const_list_expr(collector, &c.alternate, visiting)
        }
        Expression::Identifier(name) => {
            let Some(symbol) = collector.bindings.symbol(name) else {
                return false;
            };
            if collector.is_symbol_changed(symbol) || visiting.contains(&symbol) {
                return false;
            }
            let Some(init) = collector.bindings.constant_initializer(name) else {
                return false;
            };
            visiting.push(symbol);
            let ok = is_const_list_expr(collector, init, visiting);
            visiting.pop();
            ok
        }
        _ => false,
    }
}
