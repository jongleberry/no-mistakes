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
    "nullish-membership": "off",
    "nullish-disjunction": "off",
    "render-container-in-document": "off",
    "null-returning-query": "off",
    "constructed-instanceof": "off",
    "resolves-not-to-throw": "off",
    "same-call": "error",
    "defined-then-deref": "off",
  },
  report,
  jestDomSetup: true,
};
export const defaultUnfailableOptions: pluginRequire.TestNoUnfailableAssertionOptions = {};
// @ts-expect-error Severity must be error, advisory, or off.
export const invalidSeverity: TestNoUnfailableAssertionSeverity = "warn";
// @ts-expect-error Report filter must be all, error, or advisory.
export const invalidReport: TestNoUnfailableAssertionReport = "warn";
