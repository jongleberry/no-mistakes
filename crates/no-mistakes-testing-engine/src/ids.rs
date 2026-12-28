//! Rule ids shared by the core that dispatches a rule and the crate that evaluates it.

pub const COVERAGE_PATCH: &str = "coverage-patch";
pub const COVERAGE_PRODUCER_ASSERTION_OWNER: &str = "coverage-producer-assertion-owner";
pub const PLAYWRIGHT_NO_SERIAL: &str = "playwright-no-serial";
pub const TEST_CORRESPONDENCE: &str = "test-correspondence";
pub const TEST_EMAIL_DOMAIN_POLICY: &str = "test-email-domain-policy";
pub const TEST_FIXTURE_SIZE_CAP: &str = "test-fixture-size-cap";
pub const TEST_NO_DEPENDENCY_PINS: &str = "test-no-dependency-pins";
pub const TEST_NO_DUPLICATE_BODIES: &str = "test-no-duplicate-bodies";
pub const TEST_NO_LIVE_REPOSITORY_SCAN: &str = "test-no-live-repository-scan";
pub const TEST_NO_RETRIES: &str = "test-no-retries";
pub const TEST_NO_SKIPS: &str = "test-no-skips";
pub const TEST_NO_UNMOCKED_DYNAMIC_IMPORTS: &str = "test-no-unmocked-dynamic-imports";
pub const VITEST_CI_PATH_COVERAGE: &str = "vitest-ci-path-coverage";
pub const VITEST_DEFAULT_EXCLUDES: &str = "vitest-default-excludes";
pub const VITEST_PROJECT_MAPPING: &str = "vitest-project-mapping";
pub const VITEST_PROJECT_POLICY: &str = "vitest-project-policy";
pub const VITEST_TEST_CORRESPONDENCE: &str = "vitest-test-correspondence";
