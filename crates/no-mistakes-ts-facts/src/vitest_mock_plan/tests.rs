use super::{collect, VitestMockPlanFacts};
use crate::ast::with_program;
use std::path::Path;

fn parse_facts(filename: &str, source: &str) -> Option<VitestMockPlanFacts> {
    with_program(Path::new(filename), source, |program, _| {
        collect(program, None)
    })
    .expect("parse fixture source")
}

#[test]
fn proves_top_level_hoisted_mock_forms() {
    let cases = [
        (
            "string-spec.ts",
            "import { vi } from 'vitest'\nvi.mock('./dep', () => ({ value: 1 }))\n",
            vec!["./dep"],
            vec![],
        ),
        (
            "import-expr-erased.ts",
            "import { vi } from 'vitest'\nvi.mock(import('./dep'), () => ({ fn: vi.fn<typeof import('./dep').fn>().mockRejectedValue(new Error('nope')) }))\n",
            vec!["./dep"],
            vec!["./dep"],
        ),
        (
            "chained-vi-fn.ts",
            "import { vi } from 'vitest'\nvi.mock('./dep', () => ({ a: vi.fn().mockResolvedValue('ok'), b: vi.fn().mockReturnValue(null) }))\n",
            vec!["./dep"],
            vec![],
        ),
        (
            "vitest-named.ts",
            "import { vitest } from 'vitest'\nvitest.mock('./dep', () => ({ x: Promise.resolve(1) }))\n",
            vec!["./dep"],
            vec![],
        ),
        (
            "hoisted-plain-and-destructured.ts",
            "import { vi } from 'vitest'\nconst h = vi.hoisted(() => ({ a: vi.fn() }))\nconst { b, c } = vi.hoisted(() => ({ b: vi.fn(), c: 2 }))\nvi.mock(import('./dep'), () => ({ a: h.a, b, c }))\n",
            vec!["./dep"],
            vec!["./dep"],
        ),
        (
            "local-const-and-fn.ts",
            "import { vi } from 'vitest'\nvi.mock(import('./dep'), () => {\n  const noop = () => {}\n  const obj = { ok: true, noop }\n  return { useThing: () => obj }\n})\n",
            vec!["./dep"],
            vec!["./dep"],
        ),
        (
            "jsx-intrinsic.tsx",
            "import { vi } from 'vitest'\nvi.mock(import('./comp'), () => ({ Comp: ({ children }: { children?: unknown }) => <div className='x'><span>{children}</span></div> }))\n",
            vec!["./comp"],
            vec!["./comp"],
        ),
        (
            "template-literal-spec.ts",
            "import { vi } from 'vitest'\nvi.mock(`./dep`, () => ({ a: 1 }))\n",
            vec!["./dep"],
            vec![],
        ),
        (
            "import-expr-with-external-import-not-erased.ts",
            "import { vi } from 'vitest'\nimport { real } from './dep'\nvi.mock(import('./dep'), () => ({ real: vi.fn() }))\nvoid real\n",
            vec!["./dep"],
            vec![],
        ),
        (
            "import-expr-with-external-type-import-not-erased.ts",
            "import { vi } from 'vitest'\nimport type { Real } from './dep'\nvi.mock(import('./dep'), () => ({ real: vi.fn() }))\nexport type X = Real\n",
            vec!["./dep"],
            vec![],
        ),
    ];
    for (name, src, expected_full, expected_erased) in cases {
        let facts = parse_facts(name, src).unwrap_or_else(|| panic!("expected facts for {name}"));
        assert_eq!(facts.full_hoisted_mocks, expected_full, "full for {name}");
        assert_eq!(
            facts.erased_mock_specifiers, expected_erased,
            "erased for {name}"
        );
        assert!(!facts.has_global_bypass, "global bypass for {name}");
        assert!(
            facts.bypassed_specifiers.is_empty(),
            "bypassed for {name}: {:?}",
            facts.bypassed_specifiers
        );
    }
}

#[test]
fn rejects_near_misses_and_records_bypasses() {
    let cases = [
        (
            "shadowed-vi-local.ts",
            "import { vi } from 'vitest'\nfunction run(vi: { mock: (s: string, f: () => unknown) => void }) { vi.mock('./dep', () => ({})) }\nvoid run\n",
            vec!["./dep"],
            false,
        ),
        (
            "unbound-vi.ts",
            "vi.mock('./dep', () => ({}))\n",
            vec!["./dep"],
            false,
        ),
        (
            "type-only-vi.ts",
            "import type { vi } from 'vitest'\nvi.mock('./dep', () => ({}))\n",
            vec!["./dep"],
            false,
        ),
        (
            "reassigned-alias.ts",
            "import { vi } from 'vitest'\nlet m = vi\nm = {} as typeof vi\nm.mock('./dep', () => ({}))\n",
            vec!["./dep"],
            true,
        ),
        (
            "reassigned-hoisted.ts",
            "import { vi } from 'vitest'\nlet h = vi.hoisted(() => ({ a: 1 }))\nh = { a: 2 }\nvi.mock('./dep', () => ({ a: h.a }))\n",
            vec!["./dep"],
            false,
        ),
        (
            "conditional-if.ts",
            "import { vi } from 'vitest'\nif (true) { vi.mock('./dep', () => ({})) }\n",
            vec!["./dep"],
            false,
        ),
        (
            "conditional-and.ts",
            "import { vi } from 'vitest'\ntrue && vi.mock('./dep', () => ({}))\n",
            vec!["./dep"],
            false,
        ),
        (
            "nested-describe.ts",
            "import { describe, vi } from 'vitest'\ndescribe('x', () => { vi.mock('./dep', () => ({})) })\n",
            vec!["./dep"],
            false,
        ),
        (
            "optional-call.ts",
            "import { vi } from 'vitest'\nvi.mock?.('./dep', () => ({}))\n",
            vec!["./dep"],
            false,
        ),
        (
            "optional-member.ts",
            "import { vi } from 'vitest'\nvi?.mock('./dep', () => ({}))\n",
            vec!["./dep"],
            false,
        ),
        (
            "automock-one-arg.ts",
            "import { vi } from 'vitest'\nvi.mock('./dep')\n",
            vec!["./dep"],
            false,
        ),
        (
            "spy-option.ts",
            "import { vi } from 'vitest'\nvi.mock('./dep', { spy: true })\n",
            vec!["./dep"],
            false,
        ),
        (
            "do-mock.ts",
            "import { vi } from 'vitest'\nvi.doMock('./dep', () => ({}))\n",
            vec!["./dep"],
            false,
        ),
        (
            "partial-import-original.ts",
            "import { vi } from 'vitest'\nvi.mock(import('./dep'), async (importOriginal) => ({ ...(await importOriginal()), a: 1 }))\n",
            vec!["./dep"],
            false,
        ),
        (
            "factory-import-actual.ts",
            "import { vi } from 'vitest'\nvi.mock('./dep', async () => ({ ...(await vi.importActual('./dep')) }))\n",
            vec!["./dep"],
            false,
        ),
        (
            "factory-require-actual.ts",
            "import { vi } from 'vitest'\nvi.mock('./dep', () => requireActual('./dep'))\n",
            vec!["./dep"],
            false,
        ),
        (
            "factory-dynamic-import.ts",
            "import { vi } from 'vitest'\nvi.mock('./dep', () => ({ load: () => import('./other') }))\n",
            vec!["./dep"],
            false,
        ),
        (
            "factory-require.ts",
            "import { vi } from 'vitest'\nvi.mock('./dep', () => ({ load: () => require('./other') }))\n",
            vec!["./dep"],
            false,
        ),
        (
            "factory-unknown-call.ts",
            "import { vi } from 'vitest'\nimport { makeMock } from './helper'\nvi.mock('./dep', () => makeMock())\n",
            vec!["./dep"],
            false,
        ),
        (
            "factory-eval.ts",
            "import { vi } from 'vitest'\nvi.mock('./dep', () => ({ run: () => eval('1') }))\n",
            vec!["./dep"],
            true,
        ),
        (
            "factory-new-function.ts",
            "import { vi } from 'vitest'\nvi.mock('./dep', () => ({ run: () => new Function('return 1') }))\n",
            vec!["./dep"],
            true,
        ),
        (
            "factory-imported-jsx.tsx",
            "import { vi } from 'vitest'\nimport { Real } from './real'\nvi.mock('./dep', () => ({ Comp: () => <Real /> }))\n",
            vec!["./dep"],
            false,
        ),
        (
            "unmock-call.ts",
            "import { vi } from 'vitest'\nvi.mock('./dep', () => ({ a: 1 }))\nvi.unmock('./dep')\n",
            vec!["./dep"],
            false,
        ),
        (
            "do-unmock-call.ts",
            "import { vi } from 'vitest'\nvi.doUnmock('./dep')\n",
            vec!["./dep"],
            false,
        ),
        (
            "reset-modules.ts",
            "import { vi } from 'vitest'\nvi.resetModules()\n",
            vec![],
            true,
        ),
        (
            "dynamic-unmock.ts",
            "import { vi } from 'vitest'\nconst name = './dep'\nvi.unmock(name)\n",
            vec![],
            true,
        ),
        (
            "non-vitest-import-mock.ts",
            "import { vi } from './fake-vitest'\nvi.mock('./dep', () => ({}))\n",
            vec!["./dep"],
            false,
        ),
        (
            "shadowed-error-constructor.ts",
            "import { vi } from 'vitest'\nimport { Error } from './custom-error'\nvi.mock('./dep', () => ({ fail: vi.fn().mockRejectedValue(new Error('x')) }))\n",
            vec!["./dep"],
            false,
        ),
        (
            "shadowed-promise.ts",
            "import { vi } from 'vitest'\nimport { Promise } from './custom-promise'\nvi.mock('./dep', () => ({ ok: () => Promise.resolve(1) }))\n",
            vec!["./dep"],
            false,
        ),
        (
            "renamed-vi-not-hoisted.ts",
            "import { vi as v } from 'vitest'\nv.mock(import('./dep'), () => ({ x: 1 }))\n",
            vec!["./dep"],
            false,
        ),
        (
            "computed-mock-not-hoisted.ts",
            "import { vi } from 'vitest'\nvi['mock']('./dep', () => ({ x: 1 }))\n",
            vec!["./dep"],
            true,
        ),
        (
            "chained-fn-import-actual.ts",
            "import { vi } from 'vitest'\nvi.mock('./dep', () => ({ load: vi.fn(() => vi.importActual('./dep')).mockName('load') }))\n",
            vec!["./dep"],
            false,
        ),
        (
            "detached-import-actual.ts",
            "import { vi } from 'vitest'\nconst { importActual } = vi\nexport const load = () => importActual('./dep')\n",
            vec![],
            true,
        ),
        (
            "computed-import-actual.ts",
            "import { vi } from 'vitest'\nconst m = 'importActual'\nexport const load = () => vi[m]('./dep')\n",
            vec![],
            true,
        ),
        (
            "detached-static-member.ts",
            "import { vi } from 'vitest'\nconst load = vi.importActual\nexport const run = () => load('./dep')\n",
            vec![],
            true,
        ),
    ];
    for (name, src, expected_bypassed, expected_global) in cases {
        let facts = parse_facts(name, src).unwrap_or_else(|| panic!("expected facts for {name}"));
        assert!(
            facts.full_hoisted_mocks.is_empty(),
            "must not prove full mock for {name}: {:?}",
            facts.full_hoisted_mocks
        );
        assert!(
            facts.erased_mock_specifiers.is_empty(),
            "must not erase mock import for {name}: {:?}",
            facts.erased_mock_specifiers
        );
        assert_eq!(
            facts.has_global_bypass, expected_global,
            "global bypass for {name}"
        );
        assert_eq!(
            facts.bypassed_specifiers, expected_bypassed,
            "bypassed for {name}"
        );
    }
}

#[test]
fn skips_plain_files_and_ignores_unrelated_imports() {
    assert!(parse_facts("plain.ts", "export const x = 1 + 2\n").is_none());
    assert!(parse_facts(
        "unrelated-call.ts",
        "import { helper } from './other'\nhelper.run('./dep')\n"
    )
    .is_none());
}

#[test]
fn covers_factory_expressions_statements_hoisted_and_jsx() {
    let proven = [
        (
            "fn-expr-factory.ts",
            "import { vi } from 'vitest'\nconst BASE = 1 + 2\nvi.mock('./dep', function () {\n  const { a, ...rest } = { a: BASE, b: true }\n  function helper(x = 1, ...ys: number[]) {\n    ;\n    if (x) { return ys.length ? `${x}` : !x }\n    else { try { throw new TypeError('e') } catch { return undefined } finally { void rest } }\n  }\n  return { a, b: (0, NaN), c: Infinity, d: a ? Promise.reject(new Error('x')) : [1, 2], helper, run: () => helper(), iife: (() => 1)(), fn: vi.fn().mockReturnValue(1) }\n})\n",
            vec!["./dep"],
            vec![],
        ),
        (
            "nested-fn-stmts.ts",
            "import { vi } from 'vitest'\nvi.mock('./dep', () => ({\n  f: function (a: number, [b = 1, ...c]: number[]) {\n    let local = a\n    function inner() { return local }\n    { void (inner() + b) }\n    return c\n  },\n  g: vi.fn(() => { return { ok: true } }),\n}))\n",
            vec!["./dep"],
            vec![],
        ),
        (
            "jsx-attrs-and-fragments.tsx",
            "import { vi } from 'vitest'\nvi.mock(import('./ui'), () => ({\n  C: (props: Record<string, unknown>) => <><div>{<span>ok</span>}{<>{'hi'}</>}{...[]}</div><span a='1' b={<em />} c={<>t</>} {...props} d={void 0} /></>,\n}))\n",
            vec!["./ui"],
            vec!["./ui"],
        ),
        (
            "hoisted-array-and-object.ts",
            "import { vi } from 'vitest'\nconst [first, , second] = vi.hoisted(() => [vi.fn(), 0, { k: 1 }])\nconst { nested: { x } } = vi.hoisted(() => ({ nested: { x: 'ok' } }))\nvi.mock(import('./dep'), () => ({ first, second, x }))\n",
            vec!["./dep"],
            vec!["./dep"],
        ),
        (
            "spread-object-and-member.ts",
            "import { vi } from 'vitest'\nconst base = { a: 1, b: { c: 2 } }\nvi.mock('./dep', () => ({ ...base, v: base.b.c, l: base.a && base.b.c }))\n",
            vec!["./dep"],
            vec![],
        ),
    ];
    for (name, src, expected_full, expected_erased) in proven {
        let facts = parse_facts(name, src).unwrap_or_else(|| panic!("expected facts for {name}"));
        assert_eq!(facts.full_hoisted_mocks, expected_full, "full for {name}");
        assert_eq!(
            facts.erased_mock_specifiers, expected_erased,
            "erased for {name}"
        );
        assert!(!facts.has_global_bypass, "global bypass for {name}");
    }
    let rejected = [
        ("empty-factory.ts", "import { vi } from 'vitest'\nvi.mock('./dep', () => {})\n"),
        ("bad-factory-stmt.ts", "import { vi } from 'vitest'\nvi.mock('./dep', () => { for (;;) {} return {} })\n"),
        ("fn-expr-param.ts", "import { vi } from 'vitest'\nvi.mock('./dep', function (x: number) { return { x } })\n"),
        ("async-hoisted.ts", "import { vi } from 'vitest'\nconst h = vi.hoisted(async () => ({ a: 1 }))\nvi.mock('./dep', () => ({ h }))\n"),
        ("computed-hoisted.ts", "import { vi } from 'vitest'\nconst k = 'a'\nconst { [k]: v } = vi.hoisted(() => ({ a: 1 }))\nvi.mock('./dep', () => ({ v }))\n"),
        ("default-hoisted.ts", "import { vi } from 'vitest'\nconst { a = 1 } = vi.hoisted(() => ({ a: 1 }))\nvi.mock('./dep', () => ({ a }))\n"),
        ("cyclic-const.ts", "import { vi } from 'vitest'\nconst a: unknown = b\nconst b: unknown = a\nvi.mock('./dep', () => ({ a }))\n"),
        ("unknown-new.ts", "import { vi } from 'vitest'\nvi.mock('./dep', () => ({ x: new Date() }))\n"),
        ("optional-call-inside.ts", "import { vi } from 'vitest'\nvi.mock('./dep', () => ({ f: () => vi.fn()?.() }))\n"),
        ("fn-decl-param-default.ts", "import { vi } from 'vitest'\nimport { real } from './real'\nvi.mock('./dep', () => { function h(x = real()) { return x }; return { h } })\n"),
        ("catch-param-default.ts", "import { vi } from 'vitest'\nimport { real } from './real'\nvi.mock('./dep', () => ({ f: () => { try {} catch ({ a = real() }) { void a } } }))\n"),
    ];
    for (name, src) in rejected {
        let facts = parse_facts(name, src).unwrap_or_else(|| panic!("expected facts for {name}"));
        assert!(facts.full_hoisted_mocks.is_empty(), "must reject {name}");
    }
}

#[test]
fn keeps_mock_import_unerased_for_all_external_reference_forms() {
    let cases = [
        ("reexport.ts", "import { vi } from 'vitest'\nvi.mock(import('./dep'), () => ({}))\nexport { a } from './dep'\n"),
        ("export-all.ts", "import { vi } from 'vitest'\nvi.mock(import('./dep'), () => ({}))\nexport * from './dep'\n"),
        ("dyn-import.ts", "import { vi } from 'vitest'\nvi.mock(import('./dep'), () => ({}))\nexport const load = () => import('./dep')\n"),
        ("ts-import-type.ts", "import { vi } from 'vitest'\nvi.mock(import('./dep'), () => ({}))\nexport type T = import('./dep').Foo\n"),
        ("ts-import-eq.ts", "import { vi } from 'vitest'\nvi.mock(import('./dep'), () => ({}))\nimport d = require('./dep')\nvoid d\n"),
        ("cjs-require.ts", "import { vi } from 'vitest'\nvi.mock(import('./dep'), () => ({}))\nexport const d = require('./dep')\n"),
    ];
    for (name, src) in cases {
        let facts = parse_facts(name, src).unwrap_or_else(|| panic!("expected facts for {name}"));
        assert_eq!(facts.full_hoisted_mocks, vec!["./dep"], "full for {name}");
        assert!(
            facts.erased_mock_specifiers.is_empty(),
            "must not erase for {name}"
        );
    }
}
