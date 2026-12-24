use super::extract_uncalled_closures::collect_direct_anonymous_closures;
use super::*;
use oxc_allocator::Allocator;
use oxc_parser::Parser;
use oxc_span::SourceType;

fn extract_facts(source: &str) -> ImportFacts {
    let allocator = Allocator::default();
    let parsed = Parser::new(&allocator, source, SourceType::ts()).parse();
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
    extract_import_facts_from_program_with_source(&parsed.program, source)
}

#[test]
fn collect_direct_anonymous_closures_ignores_calls_and_collects_arrays() {
    let allocator = Allocator::default();
    let arr = Parser::new(&allocator, "[() => 1]", SourceType::ts())
        .parse_expression()
        .unwrap();
    let mut offsets = Vec::new();
    collect_direct_anonymous_closures(&arr, &mut offsets);
    assert_eq!(offsets.len(), 1);

    let call = Parser::new(&allocator, "run(() => 1)", SourceType::ts())
        .parse_expression()
        .unwrap();
    offsets.clear();
    collect_direct_anonymous_closures(&call, &mut offsets);
    assert!(offsets.is_empty());
}

#[test]
fn records_proved_uncalled_non_escaping_closures() {
    let source = r#"
        export function countChecks() {
            const checks = [() => 1];
            return checks.length;
        }
        export function inlineLength() {
            return [() => 2].length;
        }
        export function discarded() {
            () => 3;
            void (() => 4);
            const unused = [function () { return 5; }];
            return unused.length;
        }
        export const api = {
            count: [() => 6].length,
        };
        export function walksSafeSyntax() {
            const checks = [() => 20];
            let other = 0;
            other++;
            other += 1;
            tag`x`;
            class Box { m() { return 1; } }
            function nested() { return 1; }
            delete other.x;
            handlers[1]();
            handlers[1n]();
            handlers[false]();
            handlers[null]();
            handlers[`run`]();
            expect(checks.length).toBe(1);
            new Report(checks.length).print();
            return checks.length;
        }
    "#;
    let facts = extract_facts(source);
    let anon_offsets: Vec<u32> = facts
        .callable_scope_ids
        .iter()
        .filter(|(_, scope)| scope.contains("<anonymous:"))
        .map(|(id, _)| id.0)
        .collect();
    assert_eq!(anon_offsets.len(), 7);
    for offset in anon_offsets {
        assert!(
            facts.uncalled_closures.binary_search(&offset).is_ok(),
            "expected offset {offset} to be marked uncalled: {:?}",
            facts.uncalled_closures
        );
    }
}

#[test]
fn keeps_escaping_called_eval_with_and_reassigned_closures_conservative() {
    let source = r#"
        export function returnedClosure() {
            return () => 1;
        }
        export function returnedArray() {
            const list = [() => 2];
            return list;
        }
        export function passedCallback(items: number[]) {
            return items.map(() => 3);
        }
        export function immediateCall() {
            return (() => 4)();
        }
        export function withEval() {
            const checks = [() => 5];
            eval("checks[0]()");
            return checks.length;
        }
        export function withReassign() {
            let fn = () => 6;
            fn = () => 7;
            return fn;
        }
        export function nestedCapture() {
            const checks = [() => 8];
            const inner = () => checks.length;
            return inner();
        }
        export function switchSharedScope(n: number) {
            switch (n) {
                case 1:
                    const checks = [() => 9];
                    break;
                case 2:
                    return checks;
            }
        }
        export function nestedEval() {
            const checks = [() => 10];
            const inner = () => {
                eval("checks[0]()");
            };
            return checks.length + (inner ? 0 : 1);
        }
        export function functionConstructor() {
            const checks = [() => 11];
            const factory = new Function("return checks[0]()");
            return checks.length + (factory ? 0 : 1);
        }
        export function indirectEval() {
            const checks = [() => 12];
            (0, eval)("checks[0]()");
            return checks.length;
        }
        export function memberEval() {
            const checks = [() => 13];
            globalThis["eval"]("checks[0]()");
            return checks.length;
        }
        export function blockAfterDynamicCall() {
            const checks = [() => 14];
            {
                eval("checks[0]()");
                bar();
                new Date();
            }
            return checks.length;
        }
        export function staticMemberDynamic() {
            const checks = [() => 15];
            obj.eval("checks[0]()");
            ns.Function("return checks[0]()");
            handlers[`eval`]();
            handlers[`Function`]();
            return checks.length;
        }
        export function callThenMember() {
            const checks = [() => 16];
            foo(checks, other.length).toBe(1);
            return 0;
        }
        export function ifThenStatement() {
            const checks = [() => 17];
            if (checks) { other; }
            return 0;
        }
    "#;
    let facts = extract_facts(source);
    assert!(
        facts.uncalled_closures.is_empty(),
        "expected conservative empty uncalled_closures, got {:?}",
        facts.uncalled_closures
    );
}

#[test]
fn many_closure_bindings_preserve_independent_uses() {
    let source = include_str!("../../../../test-cases/uncalled-closures/fixture/many.ts");
    let facts = extract_facts(source);
    let expected: Vec<_> = source
        .match_indices("() =>")
        .skip(2)
        .take(1998)
        .map(|(offset, _)| offset as u32)
        .collect();
    assert_eq!(facts.uncalled_closures, expected);
}

#[test]
fn harmless_reads_exempt_only_the_underlying_array() {
    let length = include_str!("../../../../test-cases/uncalled-closures/fixture/length.ts");
    let assertions = include_str!("../../../../test-cases/uncalled-closures/fixture/assertions.ts");
    for (source, closure) in [(length, "() => 1"), (assertions, "() => \"\"")] {
        let offset = source.find(closure).unwrap() as u32;
        assert_eq!(extract_facts(source).uncalled_closures, [offset]);
    }
}
