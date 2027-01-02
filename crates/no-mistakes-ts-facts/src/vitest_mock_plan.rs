use oxc_ast::ast::{Program, Statement};
use oxc_ast_visit::Visit;
use oxc_semantic::{Semantic, SemanticBuilder};
use oxc_span::Span;
use rustc_hash::FxHashSet;

mod bindings;
pub use bindings::{
    is_hoisted_vitest_binding, is_vitest_binding_ref, is_vitest_import_declaration,
};
mod factory;
mod hoisted;
mod scan;

#[cfg(test)]
mod tests;

/// Recall-safe facts for narrowing Vitest test plans around proven full hoisted
/// `vi.mock` module replacements.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VitestMockPlanFacts {
    /// Literal specifiers from proven top-level hoisted full `vi.mock(spec, factory)` calls.
    pub full_hoisted_mocks: Vec<String>,
    /// Specifiers from proven full isolated `vi.mock(import(spec), factory)` calls that have
    /// no other import, re-export, require, or type-import reference in this file.
    pub erased_mock_specifiers: Vec<String>,
    /// Literal specifiers from any non-full mock, `doMock`, `unmock`, `doUnmock`,
    /// `importActual`, or `requireActual` call in this file.
    pub bypassed_specifiers: Vec<String>,
    /// True when this file has `resetModules`, `eval`, `Function`, `new Function`, or any
    /// mock/unmock/actual-loader call whose specifier or callee cannot be proven.
    pub has_global_bypass: bool,
}

impl VitestMockPlanFacts {
    pub fn is_empty(&self) -> bool {
        self.full_hoisted_mocks.is_empty()
            && self.erased_mock_specifiers.is_empty()
            && self.bypassed_specifiers.is_empty()
            && !self.has_global_bypass
    }
}

/// Collect proven full hoisted Vitest mocks and mock-bypass signals for a parsed program.
/// Returns `None` without building semantic state when the file has no candidate calls.
pub fn collect(
    program: &Program<'_>,
    semantic: Option<&Semantic<'_>>,
) -> Option<VitestMockPlanFacts> {
    let mut pre = scan::PreScan {
        vitest_local_names: scan::collect_vitest_local_names(program),
        ..Default::default()
    };
    pre.visit_program(program);
    pre.has_escaping_vitest_ref |= pre.vitest_id_refs > pre.vitest_static_member_objs;
    for stmt in &program.body {
        if let Statement::ExpressionStatement(expr) = stmt {
            if bindings::is_mock_call_shape(&expr.expression) {
                pre.has_top_level_mock = true;
            }
        }
    }
    if !pre.has_top_level_mock && !pre.has_any_bypass_candidate && !pre.has_escaping_vitest_ref {
        return None;
    }
    let mut facts = VitestMockPlanFacts::default();
    let owned_semantic;
    let semantic = if pre.has_top_level_mock || pre.has_escaping_vitest_ref {
        Some(match semantic {
            Some(s) if !s.nodes().is_empty() => s,
            _ => {
                owned_semantic = SemanticBuilder::new().with_build_nodes(true).build(program);
                &owned_semantic.semantic
            }
        })
    } else {
        semantic.filter(|s| !s.nodes().is_empty())
    };
    if pre.has_escaping_vitest_ref && semantic.is_some_and(scan::has_escaping_vitest_binding) {
        facts.has_global_bypass = true;
    }

    let mut proven_spans = Vec::<Span>::new();
    let mut proven_import_specs = FxHashSet::<String>::default();
    let mut full = FxHashSet::<String>::default();
    let mut bypassed = FxHashSet::<String>::default();
    if let Some(semantic) = semantic {
        let mut cache = hoisted::HoistedCache::default();
        for stmt in &program.body {
            let Statement::ExpressionStatement(expr_stmt) = stmt else {
                continue;
            };
            let oxc_ast::ast::Expression::CallExpression(call) =
                crate::syntax_helpers::unwrap_ts_wrappers(&expr_stmt.expression)
            else {
                continue;
            };
            let Some((spec, is_import_expr)) =
                bindings::proven_top_level_mock(call, semantic, &mut cache)
            else {
                continue;
            };
            proven_spans.push(call.span);
            if is_import_expr {
                proven_import_specs.insert(spec.clone());
            }
            full.insert(spec);
        }
    }

    let mut bypass = scan::BypassCollector {
        proven_spans: &proven_spans,
        semantic,
        bypassed: &mut bypassed,
        global_bypass: &mut facts.has_global_bypass,
    };
    bypass.visit_program(program);

    if !proven_import_specs.is_empty() {
        let mut outside = scan::OutsideSpecs {
            proven_spans: &proven_spans,
            specs: FxHashSet::default(),
        };
        outside.visit_program(program);
        facts.erased_mock_specifiers = proven_import_specs
            .into_iter()
            .filter(|spec| !outside.specs.contains(spec.as_str()) && !bypassed.contains(spec))
            .collect();
        facts.erased_mock_specifiers.sort();
    }

    facts.full_hoisted_mocks = full
        .into_iter()
        .filter(|spec| !bypassed.contains(spec))
        .collect();
    facts.full_hoisted_mocks.sort();
    facts.bypassed_specifiers = bypassed.into_iter().collect();
    facts.bypassed_specifiers.sort();
    (!facts.is_empty()).then_some(facts)
}

pub(super) fn in_spans(span: Span, spans: &[Span]) -> bool {
    spans
        .iter()
        .any(|outer| outer.start <= span.start && span.end <= outer.end)
}
