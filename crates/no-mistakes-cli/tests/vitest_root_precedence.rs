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
