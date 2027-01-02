use super::{bindings, in_spans};
use oxc_ast::ast::{
    Argument, CallExpression, ExportAllDeclaration, ExportFromDeclaration, Expression,
    ImportDeclaration, ImportExpression, NewExpression, StaticMemberExpression,
    TSImportEqualsDeclaration, TSImportType, TSModuleReference,
};
use oxc_ast_visit::{walk, Visit};
use oxc_semantic::Semantic;
use oxc_span::Span;
use rustc_hash::FxHashSet;

mod escape;
pub(super) use escape::{collect_vitest_local_names, has_escaping_vitest_binding};

#[derive(Default)]
pub(super) struct PreScan {
    pub(super) has_top_level_mock: bool,
    pub(super) has_any_bypass_candidate: bool,
    pub(super) has_escaping_vitest_ref: bool,
    pub(super) vitest_local_names: FxHashSet<String>,
    pub(super) vitest_id_refs: usize,
    pub(super) vitest_static_member_objs: usize,
}

impl<'a> Visit<'a> for PreScan {
    fn visit_static_member_expression(&mut self, member: &StaticMemberExpression<'a>) {
        if let Expression::Identifier(id) =
            crate::syntax_helpers::unwrap_ts_wrappers(&member.object)
        {
            if self.vitest_local_names.contains(id.name.as_str()) {
                if escape::is_bypass_property(member.property.name.as_str()) {
                    self.has_escaping_vitest_ref = true;
                }
                self.vitest_static_member_objs += 1;
            }
        }
        walk::walk_static_member_expression(self, member);
    }
    fn visit_identifier_reference(&mut self, id: &oxc_ast::ast::IdentifierReference<'a>) {
        if self.vitest_local_names.contains(id.name.as_str()) {
            self.vitest_id_refs += 1;
        }
    }
    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        if bindings::is_bypass_call_shape(call) || bindings::is_mock_method_shape(call) {
            self.has_any_bypass_candidate = true;
        }
        walk::walk_call_expression(self, call);
    }
    fn visit_new_expression(&mut self, new: &NewExpression<'a>) {
        if bindings::is_new_function(new) {
            self.has_any_bypass_candidate = true;
        }
        walk::walk_new_expression(self, new);
    }
}

pub(super) struct BypassCollector<'s, 'b, 'o> {
    pub(super) proven_spans: &'o [Span],
    pub(super) semantic: Option<&'s Semantic<'b>>,
    pub(super) bypassed: &'o mut FxHashSet<String>,
    pub(super) global_bypass: &'o mut bool,
}

impl<'a> Visit<'a> for BypassCollector<'_, '_, '_> {
    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        if !in_spans(call.span, self.proven_spans) {
            bindings::record_bypass_call(call, self.semantic, self.bypassed, self.global_bypass);
        }
        walk::walk_call_expression(self, call);
    }
    fn visit_new_expression(&mut self, new: &NewExpression<'a>) {
        if !in_spans(new.span, self.proven_spans) && bindings::is_new_function(new) {
            *self.global_bypass = true;
        }
        walk::walk_new_expression(self, new);
    }
}

pub(super) struct OutsideSpecs<'o> {
    pub(super) proven_spans: &'o [Span],
    pub(super) specs: FxHashSet<String>,
}

impl<'a> Visit<'a> for OutsideSpecs<'_> {
    fn visit_import_declaration(&mut self, decl: &ImportDeclaration<'a>) {
        if !in_spans(decl.span, self.proven_spans) {
            self.specs
                .insert(crate::ast::js_literal(&decl.source).into_owned());
        }
    }
    fn visit_export_from_declaration(&mut self, decl: &ExportFromDeclaration<'a>) {
        if !in_spans(decl.span, self.proven_spans) {
            self.specs
                .insert(crate::ast::js_literal(&decl.source).into_owned());
        }
        walk::walk_export_from_declaration(self, decl);
    }
    fn visit_export_all_declaration(&mut self, decl: &ExportAllDeclaration<'a>) {
        if !in_spans(decl.span, self.proven_spans) {
            self.specs
                .insert(crate::ast::js_literal(&decl.source).into_owned());
        }
    }
    fn visit_import_expression(&mut self, expr: &ImportExpression<'a>) {
        if !in_spans(expr.span, self.proven_spans) {
            if let Some(spec) = bindings::static_string_expr(&expr.source) {
                self.specs.insert(spec);
            }
        }
        walk::walk_import_expression(self, expr);
    }
    fn visit_ts_import_type(&mut self, ty: &TSImportType<'a>) {
        if !in_spans(ty.span, self.proven_spans) {
            self.specs
                .insert(crate::ast::js_literal(&ty.source).into_owned());
        }
        walk::walk_ts_import_type(self, ty);
    }
    fn visit_ts_import_equals_declaration(&mut self, decl: &TSImportEqualsDeclaration<'a>) {
        if !in_spans(decl.span, self.proven_spans) {
            if let TSModuleReference::ExternalModuleReference(ext) = &decl.module_reference {
                self.specs
                    .insert(crate::ast::js_literal(&ext.expression).into_owned());
            }
        }
    }
    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        if !in_spans(call.span, self.proven_spans)
            && matches!(
                crate::syntax_helpers::unwrap_ts_wrappers(&call.callee),
                Expression::Identifier(id) if id.name == "require"
            )
        {
            if let Some(spec) = call
                .arguments
                .first()
                .and_then(Argument::as_expression)
                .and_then(bindings::static_string_expr)
            {
                self.specs.insert(spec);
            }
        }
        walk::walk_call_expression(self, call);
    }
}
