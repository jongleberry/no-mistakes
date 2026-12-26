use crate::react_traits::analyze::components::ComponentDef;
use crate::react_traits::analyze::import_table::ImportTable;
use crate::react_traits::analyze::jsx_children::jsx_element_child;
use crate::react_traits::analyze::jsx_resolve::{
    collect_local_components, element_root_and_suffix,
};
use crate::react_traits::analyze::same_file::SameFile;
use crate::react_traits::traits::{context, memo, props, state, suspense};
use oxc_ast::ast::{
    ArrowFunctionExpression, ExportDefaultDeclaration, Expression, Function, Program,
    ReturnStatement, VariableDeclarator,
};
use oxc_ast_visit::{walk, Visit};
mod declaration;
mod followed;
mod hits;
mod wrappers;
pub(crate) use hits::FileTraitHits;
use oxc_span::Span;
use oxc_syntax::scope::ScopeFlags;
use std::collections::{HashMap, HashSet};
use std::path::Path;

struct FileTraitVisitor<'a> {
    wrappers: wrappers::Wrappers<'a>,
    returns: Option<bool>,
    spans: &'a [Span],
    hits: FileTraitHits,
    imports: &'a ImportTable,
    local_components: &'a HashMap<String, String>,
    file_path: &'a Path,
    dynamic_names: &'a [HashSet<String>],
    same_file: &'a SameFile<'a>,
    followed: followed::Followed,
}

fn is_null(expr: &Expression<'_>) -> bool {
    matches!(expr.get_inner_expression(), Expression::NullLiteral(_))
}

impl FileTraitVisitor<'_> {
    // ComponentDef uses the binding span for arrows and function expressions.
    fn record_binding(&mut self, span: Span, init: Option<&Expression<'_>>) {
        if init
            .and_then(|expr| self.wrappers.render_span(expr))
            .is_some_and(|render| self.hits.null_only.contains(&render))
        {
            self.hits.null_only.insert(span);
        }
    }

    fn containing_indices(&self, node: Span) -> Vec<usize> {
        self.spans
            .iter()
            .enumerate()
            .filter_map(|(i, span)| span.contains_inclusive(node).then_some(i))
            .collect()
    }
}

impl<'a> Visit<'a> for FileTraitVisitor<'a> {
    fn visit_function(&mut self, f: &Function<'a>, flags: ScopeFlags) {
        self.followed.enter(f.span, self.spans, &mut self.hits);
        let outer = self.returns.take();
        walk::walk_function(self, f, flags);
        self.followed.leave();
        if !f.generator && self.returns == Some(true) {
            self.hits.null_only.insert(f.span);
        }
        self.returns = outer;
    }

    fn visit_arrow_function_expression(&mut self, arrow: &ArrowFunctionExpression<'a>) {
        self.followed.enter(arrow.span, self.spans, &mut self.hits);
        let outer = self.returns.take();
        walk::walk_arrow_function_expression(self, arrow);
        self.followed.leave();
        if arrow.get_expression().map(is_null).or(self.returns) == Some(true) {
            self.hits.null_only.insert(arrow.span);
        }
        self.returns = outer;
    }

    fn visit_return_statement(&mut self, stmt: &ReturnStatement<'a>) {
        self.returns =
            Some(self.returns.unwrap_or(true) && stmt.argument.as_ref().is_some_and(is_null));
        walk::walk_return_statement(self, stmt);
    }

    fn visit_variable_declarator(&mut self, decl: &VariableDeclarator<'a>) {
        walk::walk_variable_declarator(self, decl);
        self.record_binding(decl.span, decl.init.as_ref());
    }

    fn visit_export_default_declaration(&mut self, export: &ExportDefaultDeclaration<'a>) {
        walk::walk_export_default_declaration(self, export);
        self.record_binding(export.span, export.declaration.as_expression());
    }

    fn visit_call_expression(&mut self, expr: &oxc_ast::ast::CallExpression<'a>) {
        let sets_state = state::call_sets_state(expr);
        let uses_memo = memo::call_is_use_memo(expr);
        self.followed.call(expr);
        if sets_state || uses_memo {
            for i in self.containing_indices(expr.span) {
                self.hits.has_state[i] |= sets_state;
                self.hits.uses_memo[i] |= uses_memo;
            }
        }
        if let Some(child) = self.same_file.created(expr) {
            let indices = self.containing_indices(expr.span);
            self.followed.add(&indices, child);
        }
        walk::walk_call_expression(self, expr);
    }

    fn visit_static_member_expression(&mut self, expr: &oxc_ast::ast::StaticMemberExpression<'a>) {
        if state::member_is_this_state(expr) {
            for i in self.containing_indices(expr.span) {
                self.hits.has_state[i] = true;
            }
        }
        walk::walk_static_member_expression(self, expr);
    }

    fn visit_jsx_opening_element(&mut self, elem: &oxc_ast::ast::JSXOpeningElement<'a>) {
        let passes_props = props::jsx_passes_component_props(elem);
        let context = context::jsx_is_context_provider(elem);
        if passes_props || context {
            for i in self.containing_indices(elem.span) {
                self.hits.passes_props[i] |= passes_props;
                self.hits.uses_context_provider[i] |= context;
            }
        }
        for i in self.containing_indices(elem.span) {
            if suspense::jsx_opening_is_suspense(elem, &self.dynamic_names[i]) {
                self.hits.uses_suspense_jsx[i] = true;
            }
        }
        walk::walk_jsx_opening_element(self, elem);
    }

    fn visit_jsx_element(&mut self, elem: &oxc_ast::ast::JSXElement<'a>) {
        let child = jsx_element_child(elem, self.imports, self.local_components, self.file_path);
        if let Some(child) = child {
            for i in self.containing_indices(elem.span) {
                self.hits.children[i].push(child.clone());
            }
        }
        if let (Some(root), None) = element_root_and_suffix(&elem.opening_element.name) {
            if let Some(child) = self.same_file.element(&root) {
                let indices = self.containing_indices(elem.span);
                self.followed.add(&indices, (root, child));
            }
        }
        walk::walk_jsx_element(self, elem);
    }

    fn visit_binding_identifier(&mut self, id: &oxc_ast::ast::BindingIdentifier<'a>) {
        let indices = self.containing_indices(id.span);
        self.followed.bind(&indices, &id.name);
    }
}

pub(crate) fn collect_file_trait_hits(
    program: &Program<'_>,
    defs: &[ComponentDef],
    dynamic_names: &[HashSet<String>],
    imports: &ImportTable,
    file_path: &Path,
    same_file: &SameFile<'_>,
) -> FileTraitHits {
    crate::diagnostics::record_ast_walk();
    let spans: Vec<Span> = defs.iter().map(|def| def.span).collect();
    let n = spans.len();
    let local_components = collect_local_components(program);
    let mut visitor = FileTraitVisitor {
        wrappers: wrappers::Wrappers::collect(program),
        returns: None,
        spans: &spans,
        hits: FileTraitHits::new(n),
        imports,
        local_components: &local_components,
        file_path,
        dynamic_names,
        same_file,
        followed: followed::Followed::new(n),
    };
    visitor.visit_program(program);
    let mut hits = visitor.hits;
    hits.helpers = visitor.followed.helpers(program);
    hits.followed = visitor.followed.finish(defs, same_file);
    declaration::fill_declaration_traits(program, defs, &mut hits);
    hits
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
