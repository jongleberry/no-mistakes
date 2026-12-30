// no-mistakes-disable-file test-correspondence: CLI subprocess tests exercise the compiled no-mistakes binary through describe
use super::describe;

#[test]
fn merged_test_root_wins_in_both_orders() {
    for form in ["forward", "reverse"] {
        let output = describe("vitest-test-root", form, "apps/a/price.test.ts");
        assert!(output.contains(" apps/a/price.test.ts"), "{output}");
    }
}

#[test]
fn vitest_root_follows_merge_and_replacement() {
    for form in [
        "replace-property",
        "replace-spread",
        "replace-earlier",
        "replace-object",
    ] {
        let output = describe("vitest-replaced-root", form, "web/a/price.test.ts");
        assert!(output.contains(" web/a/price.test.ts"), "{form}: {output}");
    }
}

#[test]
fn vitest_undefined_test_root_keeps_outer_root() {
    for form in [
        "undef-after-root",
        "undef-before-root",
        "undef-clears-nested",
        "undef-clears-nested-before-root",
        "undef-merge",
    ] {
        let web = describe("vitest-replaced-root", form, "web/a/price.test.ts");
        assert!(web.contains(" web/a/price.test.ts"), "{form}: {web}");
        let apps = describe("vitest-replaced-root", form, "apps/a/price.test.ts");
        assert!(!apps.contains(" apps/a/price.test.ts"), "{form}: {apps}");
    }
    let apps = describe(
        "vitest-replaced-root",
        "undef-merge-keeps-nested",
        "apps/a/price.test.ts",
    );
    assert!(apps.contains(" apps/a/price.test.ts"), "{apps}");
    let web = describe(
        "vitest-replaced-root",
        "undef-merge-keeps-nested",
        "web/a/price.test.ts",
    );
    assert!(!web.contains(" web/a/price.test.ts"), "{web}");
}
