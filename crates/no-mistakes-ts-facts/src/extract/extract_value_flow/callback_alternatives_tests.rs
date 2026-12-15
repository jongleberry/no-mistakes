use super::*;
use crate::extract::extract_import_facts_from_program_with_source_and_demands;
use crate::extract::ImportFacts;
use crate::fx::FxHashMap;
use oxc_allocator::Allocator;
use oxc_parser::Parser;
use oxc_span::SourceType;

fn facts(source: &str) -> ImportFacts {
    let allocator = Allocator::default();
    let parsed = Parser::new(&allocator, source, SourceType::mjs().with_typescript(true)).parse();
    assert!(parsed.diagnostics.is_empty(), "{:?}", parsed.diagnostics);
    extract_import_facts_from_program_with_source_and_demands(
        &parsed.program,
        source,
        false,
        false,
        true,
    )
}

fn entry<'a>(
    entries: &'a FxHashMap<(u32, u32, usize), ValueExpression>,
    source: &str,
    needle: &str,
) -> &'a ValueExpression {
    let start = source.find(needle).unwrap() as u32;
    entries
        .iter()
        .find(|((call_start, _, slot), _)| *call_start == start && *slot == 0)
        .unwrap_or_else(|| panic!("missing callback projection for {needle}"))
        .1
}

fn argument<'a>(facts: &'a ImportFacts, source: &str, needle: &str) -> &'a ValueExpression {
    entry(&facts.value_flow.callbacks.arguments, source, needle)
}

fn invocation<'a>(facts: &'a ImportFacts, source: &str, needle: &str) -> &'a ValueExpression {
    entry(
        &facts.value_flow.callbacks.invocation_arguments,
        source,
        needle,
    )
}

#[test]
fn nullish_literal_arms_retain_their_truthiness() {
    let source = r#"
function use(value: unknown) { void value; }
const fallback = () => {};
use(0 ?? fallback);
use(false ?? fallback);
use('' ?? fallback);
"#;
    let facts = facts(source);
    for needle in [
        "use(0 ?? fallback)",
        "use(false ?? fallback)",
        "use('' ?? fallback)",
    ] {
        let ValueExpression::Nullish(left, _) = argument(&facts, source, needle) else {
            panic!("{needle} should stay a nullish alternative");
        };
        assert_eq!(left.as_ref(), &ValueExpression::Scalar(false), "{needle}");
    }
}

#[test]
fn conditional_and_short_circuit_alternatives_keep_their_shape() {
    let source = r#"
function use(value: unknown) { void value; }
const flag = Math.random() > 0.5;
const leftCallback = () => {};
const rightCallback = () => {};
use(flag ? leftCallback : rightCallback);
use(leftCallback ?? rightCallback);
use(leftCallback && rightCallback);
use(leftCallback || rightCallback);
use(true && rightCallback);
use(false && rightCallback);
use(false || rightCallback);
use(true || rightCallback);
"#;
    let facts = facts(source);
    assert!(matches!(
        argument(&facts, source, "use(flag ? leftCallback : rightCallback)"),
        ValueExpression::Either(_, _)
    ));
    assert!(matches!(
        argument(&facts, source, "use(leftCallback ?? rightCallback)"),
        ValueExpression::Nullish(_, _)
    ));
    assert!(matches!(
        argument(&facts, source, "use(leftCallback && rightCallback)"),
        ValueExpression::ShortCircuit(ShortCircuitOperator::And, _, _)
    ));
    assert!(matches!(
        argument(&facts, source, "use(leftCallback || rightCallback)"),
        ValueExpression::ShortCircuit(ShortCircuitOperator::Or, _, _)
    ));
    for (needle, selected) in [
        ("use(true && rightCallback)", true),
        ("use(false && rightCallback)", false),
        ("use(false || rightCallback)", true),
        ("use(true || rightCallback)", false),
    ] {
        let value = argument(&facts, source, needle);
        if selected {
            assert!(
                matches!(value, ValueExpression::Named { name, .. } if name == "rightCallback"),
                "{needle}: {value:?}"
            );
        } else {
            assert_eq!(value, &ValueExpression::Unknown, "{needle}");
        }
    }
}

#[test]
fn computed_member_invocation_preserves_receiver_provenance_without_selecting_it() {
    let source = r#"
function use(value: unknown) { void value; }
const fallback = () => {};
const factory = () => ({ first() {}, second() {} });
const callbacks = factory();
const key = Math.random() > 0.5 ? "first" : "second";
use(callbacks[key]);
use(callbacks[key] ?? fallback);
use((0, callbacks[key]));
async function run() {
    use(await callbacks[key]);
}
void run;
"#;
    let facts = facts(source);

    let direct = "use(callbacks[key])";
    assert!(matches!(
        invocation(&facts, source, direct),
        ValueExpression::OpaqueMember(_)
    ));
    assert!(!matches!(
        argument(&facts, source, direct),
        ValueExpression::OpaqueMember(_)
    ));

    let nullish = "use(callbacks[key] ?? fallback)";
    let ValueExpression::Nullish(left, _) = argument(&facts, source, nullish) else {
        panic!("computed nullish projection should keep both sides");
    };
    assert!(
        matches!(left.as_ref(), ValueExpression::Either(_, fallback) if matches!(fallback.as_ref(), ValueExpression::Unknown)),
        "the missing computed key stays an unknown escape alternative: {left:?}"
    );

    let sequence = "use((0, callbacks[key]))";
    assert!(matches!(
        invocation(&facts, source, sequence),
        ValueExpression::OpaqueMember(_)
    ));
    assert!(!matches!(
        argument(&facts, source, sequence),
        ValueExpression::OpaqueMember(_)
    ));

    let awaited = "use(await callbacks[key])";
    let ValueExpression::Awaited(selected) = invocation(&facts, source, awaited) else {
        panic!("awaited invocation should retain the awaited wrapper");
    };
    assert!(
        matches!(selected.as_ref(), ValueExpression::OpaqueMember(_)),
        "awaited computed invocation should stay opaque: {selected:?}"
    );
    let ValueExpression::Awaited(escaped) = argument(&facts, source, awaited) else {
        panic!("awaited escape projection should retain the awaited wrapper");
    };
    assert!(
        !matches!(escaped.as_ref(), ValueExpression::OpaqueMember(_)),
        "the escape projection keeps receiver provenance rather than an opaque property"
    );
}
