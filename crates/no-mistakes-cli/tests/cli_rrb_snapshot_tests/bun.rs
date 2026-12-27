use super::{assert_saved_fixture, c};

#[test]
fn bun_mock_registrations_and_test_forms() {
    assert_saved_fixture(
        "bun_mock_registrations",
        &[
            c(
                "mocks",
                "test-no-unmocked-dynamic-imports/fixture/bun",
                ".no-mistakes.yml",
            ),
            c(
                "bun",
                "test-no-unmocked-dynamic-imports/fixture/bun-audit/bun",
                ".no-mistakes.yml",
            ),
            c(
                "vitest",
                "test-no-unmocked-dynamic-imports/fixture/bun-audit/vitest",
                ".no-mistakes.yml",
            ),
        ],
    );
}

#[test]
fn bun_mock_order() {
    assert_saved_fixture(
        "bun_mock_order",
        &[c(
            "order",
            "test-no-unmocked-dynamic-imports/fixture/bun-order",
            ".no-mistakes.yml",
        )],
    );
}
