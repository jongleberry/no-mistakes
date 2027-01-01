// no-mistakes-disable-file test-correspondence: integration coverage of nested append forms spans the program lowering and execution modules
//! Nested append expressions stay visible or fail closed.

use super::{exec, load};

// An append nested in an expression form is never dropped: the helper's SQL
// holds the appended text, or the helper is unproven.

/// Forms the helper is read through.
const APPENDED: &[&str] = &[
    "trustedTagHole",
    "arrayElement",
    "objectValue",
    "objectTextValue",
    "strictEquality",
    "looseInequality",
    "not",
    "typeOf",
    "conditionalTest",
    "conditionalConsequent",
    "conditionalAlternate",
    "andLeft",
    "andRight",
    "orRight",
    "nullishRight",
    "parenthesized",
    "asExpression",
    "satisfiesExpression",
    "nonNull",
    "angleAssertion",
    "appendArgument",
    "appendReceiver",
];

/// Forms the helper is not read through, so its call stays unproven.
const UNPROVEN: &[&str] = &[
    "templateHole",
    "otherTagHole",
    "rawTagHole",
    "arraySpread",
    "objectComputedKey",
    "objectSpread",
    "arrowCalled",
    "functionCalled",
    "classStaticBlock",
    "classComputedKey",
    "classHeritage",
    "assignment",
    "assignmentOperator",
    "assignmentTarget",
    "additionLeft",
    "additionRight",
    "relational",
    "instanceOf",
    "inOperator",
    "negation",
    "voidOperator",
    "deleteOperator",
    "update",
    "sequence",
    "callArgument",
    "ignoredCallArgument",
    "ignoredCallArray",
    "callSpreadArgument",
    "callMemberArgument",
    "callee",
    "calleeOfCall",
    "optionalCall",
    "optionalMemberCall",
    "newArgument",
    "staticMemberObject",
    "computedMemberObject",
    "computedMemberKey",
    "optionalMemberObject",
    "importArgument",
    "instantiation",
    "joinReceiver",
    "joinSeparator",
    "joinText",
    "awaited",
    "yielded",
];

#[test]
fn an_append_inside_an_expression_is_kept_or_unproven() {
    let p = load("nested-append.ts");
    for name in APPENDED {
        let outcomes = exec(&p, name, &[]).unwrap_or_else(|| panic!("{name} is unproven"));
        assert!(
            !outcomes.is_empty() && outcomes.iter().all(|sql| sql.contains("appended")),
            "{name}: {outcomes:?}"
        );
    }
    for name in UNPROVEN {
        assert_eq!(exec(&p, name, &[]), None, "{name}");
    }
}
