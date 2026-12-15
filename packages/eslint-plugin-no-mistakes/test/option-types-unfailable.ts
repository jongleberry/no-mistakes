import type {
  TestNoUnfailableAssertionCode,
  TestNoUnfailableAssertionOptions,
  TestNoUnfailableAssertionReport,
  TestNoUnfailableAssertionSeverity,
} from "../src/index.js";
import type pluginRequire = require("../src/index.js");

export const code: TestNoUnfailableAssertionCode = "throwing-query";
export const severity: TestNoUnfailableAssertionSeverity = "error";
export const report: TestNoUnfailableAssertionReport = "error";
export const unfailableOptions: TestNoUnfailableAssertionOptions = {
  severities: {
    [code]: severity,
    "non-negative-bound": "off",
    "render-container-in-document": "off",
    "null-returning-query": "off",
    "defined-then-deref": "off",
  },
  report,
  jestDomSetup: true,
  expectSources: ["../helpers/test.mts"],
};
export const defaultUnfailableOptions: pluginRequire.TestNoUnfailableAssertionOptions = {};
// @ts-expect-error Severity must be error, advisory, or off.
export const invalidSeverity: TestNoUnfailableAssertionSeverity = "warn";
// @ts-expect-error Report filter must be all, error, or advisory.
export const invalidReport: TestNoUnfailableAssertionReport = "warn";
// @ts-expect-error Nullish membership moved to test-no-nullish-tolerant-assertion.
export const movedMembershipCode: TestNoUnfailableAssertionCode = "nullish-membership";
// @ts-expect-error Nullish disjunction moved to test-no-nullish-tolerant-assertion.
export const movedDisjunctionCode: TestNoUnfailableAssertionCode = "nullish-disjunction";
// @ts-expect-error Constructed instanceof moved to test-no-nullish-tolerant-assertion.
export const movedInstanceofCode: TestNoUnfailableAssertionCode = "constructed-instanceof";
// @ts-expect-error Resolves not-to-throw moved to test-no-nullish-tolerant-assertion.
export const movedResolvesCode: TestNoUnfailableAssertionCode = "resolves-not-to-throw";
// @ts-expect-error Same-call moved to test-no-nullish-tolerant-assertion.
export const movedSameCallCode: TestNoUnfailableAssertionCode = "same-call";
