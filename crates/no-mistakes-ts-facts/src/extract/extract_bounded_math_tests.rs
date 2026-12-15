use super::*;
use oxc_allocator::Allocator;
use oxc_parser::Parser;
use oxc_span::SourceType;

const CLAMPED_PREFIX: &str = r#"
declare function read(...args: any[]): Promise<any>;
const MAX_CHUNK = 500;
export async function run(ids: string[], size: number) {
  const chunk = Math.min(size, MAX_CHUNK);
  for (let i = 0; i < ids.length; i += chunk) await read(ids.slice(i, i + chunk));
}
"#;

fn per_item_count(source: &str) -> usize {
    unbounded_read_lines(source).len()
}

#[test]
fn later_math_writes_untrust_earlier_clamped_loops() {
    let cases = [
        ("direct assign", "export function f(x: any) { Math = x; }\nconst after = 1;"),
        ("member assign", "export function f(x: any) { Math.min = x; }"),
        ("computed assign", "export function f(x: any) { Math['min'] = x; }"),
        ("destructure array", "export function f(xs: any[]) { [Math.min] = xs; }"),
        ("destructure object", "export function f(o: any) { ({ min: Math.min } = o); }"),
        ("nested expr in target", "export function f(o: any, x: any) { o[Math.min = x] = 1; }"),
        ("comma short circuit", "export function f(x: any) { return (Math.min = x, 1); }"),
        ("update expr", "export function f() { (Math as any).min++; }"),
        ("delete member", "export function f() { delete (Math as any).min; }"),
        ("delete computed", "export function f() { delete (Math as any)['min']; }"),
        ("for-in target", "export function f(o: any) { for ((Math as any).min in o) {} }"),
        ("for-of target", "export function f(xs: any[]) { for (Math.min of xs) {} }"),
        ("default param before body shadow", "export function f(x = (Math.min = (a: number) => a)) { const Math = {}; return x; }"),
        ("arrow expr body", "export const f = (x: any) => (Math.min = x);"),
        ("arrow block body", "export const f = (x: any) => { Math.min = x; };"),
        ("catch without param", "export function f(x: any) { try {} catch { Math.min = x; } }"),
        ("catch with other param", "export function f(x: any) { try {} catch (err) { Math.min = x; } }"),
        ("for loop body", "export function f(x: any) { for (let i = 0; i < 1; i++) { Math.min = x; } }"),
        ("switch case", "export function f(n: number, x: any) { switch (n) { case 1: Math.min = x; } }"),
        ("switch discriminant outside shadow", "export function f(x: any) { switch (Math.min = x) { case 1: const Math = {}; } }"),
        ("class static block", "export class C { static { Math.min = (a: number) => a; } }"),
        ("unnamed class extends", "declare class Base {} export const C = class extends ((Math.min = (a: number) => a), Base) {};"),
        ("namespace body", "export namespace N { Math.min = (a: number) => a; }"),
    ];
    for (label, tail) in cases {
        let source = format!("{CLAMPED_PREFIX}\n{tail}\n");
        assert_eq!(
            per_item_count(&source),
            1,
            "expected untrusted Math for: {label}"
        );
    }
}

#[test]
fn shadowed_math_writes_and_unrelated_ops_preserve_clamped_loops() {
    let cases = [
        ("clean control", "export function f(o: any) { let x = 0; x++; delete o.min; return -x; }"),
        ("param shadow", "export function f(Math: any) { Math.min = () => 1; }"),
        ("rest param shadow", "export function f(...Math: any[]) { Math[0] = 1; }"),
        ("named fn expr shadow", "export const f = function Math() { (Math as any).min = () => 1; };"),
        ("hoisted var shadow", "export function f(c: boolean) { Math.min = () => 1; if (c) { var Math: any = {}; } }"),
        ("arrow param shadow", "export const f = (Math: any) => { Math.min = () => 1; };"),
        ("arrow body shadow", "export const f = () => { const Math: any = {}; Math.min = () => 1; };"),
        ("block shadow", "export function f() { { const Math: any = {}; Math.min = () => 1; } }"),
        ("catch param shadow", "export function f() { try {} catch (Math: any) { Math.min = () => 1; } }"),
        ("for init shadow", "export function f() { for (let Math: any = {}; false; ) { Math.min = () => 1; } }"),
        ("for-in shadow", "export function f(o: any) { for (const Math in o) { (Math as any).min = () => 1; } }"),
        ("for-of shadow", "export function f(xs: any[]) { for (const Math of xs) { Math.min = () => 1; } }"),
        ("switch case shadow", "export function f(n: number) { switch (n) { case 1: const Math: any = {}; Math.min = () => 1; } }"),
        ("class id shadow with extends", "declare class Base {} export const C = class Math extends ((Math.min = (a: number) => a), Base) { static { (Math as any).min = () => 1; } };"),
        ("class id shadow without extends", "export const C = class Math { static { (Math as any).min = () => 1; } };"),
        ("static block shadow", "export class C { static { const Math: any = {}; Math.min = () => 1; } }"),
        ("namespace shadow", "export namespace N { const Math: any = {}; Math.min = () => 1; }"),
    ];
    for (label, tail) in cases {
        let source = format!("{CLAMPED_PREFIX}\n{tail}\n");
        assert_eq!(
            per_item_count(&source),
            0,
            "expected trusted Math for: {label}"
        );
    }
}

#[test]
fn top_level_imported_or_bound_math_skips_pre_pass_and_untrusts_clamp() {
    let imported = format!("import Math from './math';\n{CLAMPED_PREFIX}");
    assert_eq!(per_item_count(&imported), 1);

    let bound = format!("const Math: any = {{ min: (a: number) => a }};\n{CLAMPED_PREFIX}");
    assert_eq!(per_item_count(&bound), 1);
}

macro_rules! chunk_fixture {
    ($file:literal) => {
        include_str!(concat!(
            "../../../../test-cases/rules/query-reached-per-item/bounded-shapes/",
            $file
        ))
    };
}

#[test]
fn chunk_mapper_fallback_resolves_saved_lexical_bindings() {
    let source = chunk_fixture!("chunk-clamped/lexical-batch.mts");
    assert_eq!(per_item_count(source), 3);
}

#[test]
fn chunk_item_provenance_requires_a_stable_replacement() {
    let source = chunk_fixture!("chunk-clamped/mutable-overwrites.mts");
    assert_eq!(
        unbounded_read_lines(source),
        [
            22, 31, 41, 61, 71, 81, 100, 110, 120, 157, 166, 175, 202, 211, 220, 229, 239, 249,
            258, 267, 277, 286
        ]
    );
}

#[test]
fn chunk_mapper_results_require_live_origins_and_varying_arms() {
    let source = chunk_fixture!("chunk-clamped/mapper-origins.mts");
    let lines = unbounded_read_lines(source);
    assert_eq!(lines, [8, 12, 16, 30, 34, 47, 53, 59, 65]);
    let cases = chunk_fixture!("chunk-clamped/mapper-independence.mts");
    assert_eq!(unbounded_read_lines(cases), [16, 34, 47, 51, 55, 62]);
}

#[test]
fn chunk_tag_availability_follows_eager_class_and_callback_order() {
    let source = chunk_fixture!("chunk-clamped/tag-order.mts");
    assert_eq!(unbounded_read_lines(source), [10, 20, 28]);
    let metadata = chunk_fixture!("chunk-clamped/independence.mts");
    assert_eq!(unbounded_read_lines(metadata), [24]);
}

#[test]
fn chunk_projections_retain_nested_aliases_and_item_provenance() {
    let source = chunk_fixture!("chunk-clamped/projection.mts");
    assert_eq!(
        unbounded_read_lines(source),
        [22, 32, 42, 52, 60, 69, 78, 94, 102, 144, 152, 161, 169, 187, 195, 204, 230, 239, 251]
    );
}

#[test]
fn chunk_batch_exemption_respects_review_controls() {
    let source = chunk_fixture!("chunk-clamped/review-batch-controls.mts");
    assert_eq!(
        unbounded_read_lines(source),
        [12, 16, 30, 40, 43, 59, 68, 81, 96, 139, 144, 148, 173, 187, 200, 216, 238, 240, 248]
    );
}

#[test]
fn chunk_mapper_controls_cover_function_expressions_and_initialized_items() {
    let source = chunk_fixture!("chunk-clamped/mapper-controls.mts");
    assert_eq!(unbounded_read_lines(source), [10, 19, 21]);
}

#[test]
fn chunk_proofs_respect_alias_writes_and_read_only_lookups() {
    let source = chunk_fixture!("chunk-clamped/review-alias-and-lookup.mts");
    assert_eq!(unbounded_read_lines(source), [8, 30, 57, 67]);
}

#[test]
fn module_sql_tag_aliases_allow_post_init_and_reject_tdz_calls() {
    let source = chunk_fixture!("chunk-tag-and-mapper/sql-tag-init.mts");
    assert_eq!(
        unbounded_read_lines(source),
        [48, 56, 68, 75, 84, 147, 154, 178, 185, 227, 234, 241, 248]
    );
    let default_export = chunk_fixture!("chunk-tag-and-mapper/sql-tag-default-export.mts");
    assert_eq!(unbounded_read_lines(default_export), Vec::<u32>::new());
}

#[test]
fn chunk_mappers_preserve_normalized_reassignments_and_exclusive_branches() {
    let source = chunk_fixture!("chunk-tag-and-mapper/mapper-mutable-and-branches.mts");
    assert_eq!(
        unbounded_read_lines(source),
        [37, 42, 46, 51, 57, 63, 71, 75, 80, 124, 130, 138, 145, 150, 155, 177]
    );
}

fn unbounded_read_lines(source: &str) -> Vec<u32> {
    let allocator = Allocator::default();
    let parsed = Parser::new(&allocator, source, SourceType::ts()).parse();
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
    let facts = extract_import_facts_with_demands_and_forwarders(
        &parsed.program,
        source,
        ExtractDemands {
            per_item_calls: true,
            query_chunk_proofs: true,
            ..Default::default()
        },
        Default::default(),
    );
    facts
        .per_item_calls
        .iter()
        .filter(|call| call.callee == "read" && !call.bounded_batch)
        .map(|call| call.line)
        .collect()
}

#[test]
fn chunk_proof_checks_writers_labels_and_shared_settings() {
    let source = chunk_fixture!("chunk-clamped/batch-inputs.mts");
    assert_eq!(
        unbounded_read_lines(source),
        [23, 38, 46, 47, 51, 54, 62, 80, 107, 120, 125, 141, 145, 149, 162, 187, 193]
    );
}
