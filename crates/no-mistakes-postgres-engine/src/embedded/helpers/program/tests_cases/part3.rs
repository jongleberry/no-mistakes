use super::*;

#[test]
fn typeof_tests_on_values_that_can_still_be_undefined_keep_both_branches() {
    let p = load("exec.ts");
    let both = ["void+0: WHERE id = $1", "void+0:"];
    // An optional parameter can be undefined however the argument is annotated.
    assert_eq!(
        exec(
            &p,
            "optionalTypeofParam",
            &[SiteArg::Builder, SiteArg::Scalar]
        )
        .unwrap(),
        both
    );
    // So can an explicit `string | undefined` union.
    assert_eq!(
        exec(
            &p,
            "undefinedUnionTypeofParam",
            &[SiteArg::Builder, SiteArg::Scalar]
        )
        .unwrap(),
        both
    );
    // The negated test with an early return keeps the same two paths.
    assert_eq!(
        exec(
            &p,
            "optionalTypeofEarlyReturn",
            &[SiteArg::Builder, SiteArg::Scalar]
        )
        .unwrap(),
        both
    );
    // A default replaces undefined, so the type test is exact again.
    assert_eq!(
        exec(
            &p,
            "defaultedTypeofParam",
            &[SiteArg::Builder, SiteArg::Scalar]
        )
        .unwrap(),
        ["void+0: WHERE id = $1"]
    );
    // An optional property of a destructured object can be undefined.
    let opts = object(&[("name", SiteArg::Scalar)]);
    assert_eq!(
        exec(
            &p,
            "optionalTypeofDestructured",
            &[SiteArg::Builder, opts.clone()]
        )
        .unwrap(),
        both
    );
    // Its destructuring default replaces undefined, like a parameter default.
    assert_eq!(
        exec(
            &p,
            "defaultedTypeofDestructured",
            &[SiteArg::Builder, opts.clone()]
        )
        .unwrap(),
        ["void+0: WHERE id = $1"]
    );
    // The same property read through a spread copy.
    assert_eq!(
        exec(&p, "optionalTypeofSpread", &[SiteArg::Builder, opts]).unwrap(),
        both
    );
}
