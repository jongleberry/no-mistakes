use super::super::object_bindings::Collector;
use super::{DebounceEvaluator, DebounceTtlVerdict};
use no_mistakes_ts_facts::ast::js_literal;
use oxc_allocator::Allocator;
use oxc_ast::ast::{Argument, CallExpression, Expression};
use oxc_ast::ast_kind::AstKind;
use oxc_ast_visit::{walk, Visit};
use oxc_parser::Parser;
use oxc_semantic::SemanticBuilder;
use oxc_span::SourceType;
use oxc_syntax::scope::{ScopeFlags, ScopeId};
use std::cell::Cell;
use std::collections::BTreeMap;
use std::path::Path;

impl<'a> Visit<'a> for Collector<'a> {
    fn enter_node(&mut self, kind: AstKind<'a>) {
        self.enter_node(kind);
    }

    fn enter_scope(&mut self, _flags: ScopeFlags, scope_id: &Cell<Option<ScopeId>>) {
        self.enter_scope(scope_id);
    }

    fn leave_node(&mut self, kind: AstKind<'a>) {
        self.leave_node(kind);
    }
}

struct Enqueues<'a, 'eval, 'ctx> {
    evaluator: &'eval DebounceEvaluator<'a, 'ctx>,
    verdicts: BTreeMap<String, DebounceTtlVerdict>,
}

impl<'a> Visit<'a> for Enqueues<'a, '_, '_> {
    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        if let Expression::StaticMemberExpression(member) = &call.callee {
            if member.property.name == "add" {
                if let [Argument::StringLiteral(job), _, options, ..] = call.arguments.as_slice() {
                    if let Some(options) = options.as_expression() {
                        self.verdicts.insert(
                            js_literal(job).into_owned(),
                            self.evaluator.options(options),
                        );
                    }
                }
            }
        }
        walk::walk_call_expression(self, call);
    }
}

fn fixture(name: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../test-cases/queue-ast-hop");
    std::fs::read_to_string(path.join(name)).expect("saved queue fixture")
}

#[test]
fn evaluates_saved_enqueue_options_with_scoping_and_spread_order() {
    use DebounceTtlVerdict::{Abstain, Clean, Finding};

    let source = fixture("debounce-ttl-review/fixture/cases.ts");
    let allocator = Allocator::default();
    let parsed = Parser::new(&allocator, &source, SourceType::ts()).parse();
    assert!(parsed.diagnostics.is_empty());
    let semantic = SemanticBuilder::new().build(&parsed.program);
    let mut collector = Collector::default();
    collector.visit_program(&parsed.program);
    let bindings = collector.into_bindings();
    let evaluator = DebounceEvaluator {
        object_bindings: &bindings,
        const_strings: &Default::default(),
        scoping: Some(semantic.semantic.scoping()),
        job_frames: &[],
    };
    let mut calls = Enqueues {
        evaluator: &evaluator,
        verdicts: BTreeMap::new(),
    };
    calls.visit_program(&parsed.program);

    for (expected, names) in [
        (Clean, &["alias-absent", "void-ttl", "mode-null"][..]),
        (
            Finding,
            &[
                "alias-number",
                "spread-then-key",
                "shadow-ttl",
                "satisfies-opts",
                "assert-opts",
                "computed-then-explicit",
                "null-spread",
                "spread-null-const",
                "spread-getter-overridden",
                "spread-replaced-inner-getter",
                "computed-proto-replaces-getter",
                "shorthand-proto-replaces-getter",
                "method-proto-replaces-getter",
                "spread-getter-then-literals",
                "spread-replaced-getter-inline",
                "spread-replaced-getter-nested",
                "spread-getter-setter-then-spread",
                "spread-setter-only-replaces-getter",
            ][..],
        ),
        (
            Abstain,
            &[
                "later-spread",
                "cond-ttl",
                "member-ttl",
                "call-ttl",
                "computed-key",
                "spread-bomb",
                "spread-unbound",
                "spread-opaque-const",
                "spread-call",
                "computed-dedup-key",
                "dedup-unbound",
                "dedup-call",
                "ttl-unbound",
                "ttl-reassigned",
                "ttl-no-init",
                "ttl-deep-alias",
                "ttl-late",
                "dedup-cycle",
                "spread-budget",
                "spread-getter-mutation",
                "spread-alias-budget",
                "options-alias-budget",
                "prototype-initializer-keeps-getter",
                "spread-getter-mutates-later",
                "spread-getter-deleted-binding-keeps-getter",
                "spread-getter-taints-replacement-binding",
                "spread-getter-unreplaced-other-spread",
                "spread-getter-saboteur-spread",
                "spread-getter-proto-spread",
                "spread-getter-computed-key-getter",
                "spread-getter-noop-spread",
                "spread-getter-opaque-spread",
                "spread-getter-nested-opaque-spread",
                "spread-direct-setter-keeps-getter",
                "mode-method",
                "ttl-method",
            ][..],
        ),
    ] {
        for name in names {
            assert_eq!(calls.verdicts[*name], expected, "{name}");
        }
    }
}

#[test]
fn object_binding_lookups_reuse_the_named_group() {
    let source = fixture("job-scheduler-template/fixture/arrow-scope.ts");
    let allocator = Allocator::default();
    let parsed = Parser::new(&allocator, &source, SourceType::ts()).parse();
    assert!(parsed.diagnostics.is_empty());
    let mut collector = Collector::default();
    collector.visit_program(&parsed.program);
    let bindings = collector.into_bindings();
    assert!(!bindings.is_indexed());

    let options = bindings.named("options");
    assert_eq!(options.len(), 4);
    assert_eq!(bindings.named("wrap").len(), 2);
    assert!(bindings.named("missing").is_empty());
    let option = bindings.lookup("options", 0).unwrap();
    assert!(std::ptr::eq(option, &options[0]));
    assert!(std::ptr::eq(options, bindings.named("options")));
}

#[test]
fn followup_cases_scope_modes_abstain_on_mutations_and_accept_absent_options() {
    use DebounceTtlVerdict::{Abstain, Clean, Finding};

    let source = fixture("debounce-ttl-followups/fixture/cases.ts");
    let allocator = Allocator::default();
    let parsed = Parser::new(&allocator, &source, SourceType::ts()).parse();
    assert!(parsed.diagnostics.is_empty());
    let semantic = SemanticBuilder::new().build(&parsed.program);
    let mut collector = Collector::default();
    collector.visit_program(&parsed.program);
    let bindings = collector.into_bindings();
    let evaluator = DebounceEvaluator {
        object_bindings: &bindings,
        const_strings: &Default::default(),
        scoping: Some(semantic.semantic.scoping()),
        job_frames: &[],
    };
    let mut calls = Enqueues {
        evaluator: &evaluator,
        verdicts: BTreeMap::new(),
    };
    calls.visit_program(&parsed.program);

    for (expected, names) in [
        (
            Clean,
            &[
                "shadowed-mode-clean",
                "inline-undef-opts",
                "inline-null-opts",
                "const-undef-opts",
                "const-null-opts",
                "const-null-dedup",
                "const-str-dedup",
            ][..],
        ),
        (
            Finding,
            &[
                "outer-mode-finding",
                "alias-mode-finding",
                "template-mode-finding",
                "namespace-shadowed-opts-finding",
                "merged-ns-private-finding",
            ][..],
        ),
        (
            Abstain,
            &[
                "mutable-mode-abstain",
                "mutated-opts",
                "mutated-dedup",
                "mutated-spread",
                "mutated-alias-dedup",
                "mutated-destructured-opts",
                "mutated-update-dedup",
                "mutated-cast-dedup",
                "mutated-delete-dedup",
                "mutated-array-target",
                "mutated-array-rest-target",
                "mutated-obj-rest-target",
                "mutated-array-no-rest",
                "mutated-non-null",
                "mutated-chain-opts",
                "merged-ns-export-abstain",
            ][..],
        ),
    ] {
        for name in names {
            assert_eq!(calls.verdicts[*name], expected, "{name}");
        }
    }
}
