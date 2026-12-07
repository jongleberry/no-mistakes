"use strict";

const DEFAULT_SEVERITIES = {
  "defined-by-type": "error",
  "same-value": "error",
  "truthy-by-type": "error",
  "non-negative-bound": "error",
  "nullish-membership": "error",
  "nullish-disjunction": "error",
  "throwing-query": "advisory",
  unanalyzable: "advisory",
  "discarded-locator": "advisory",
  "defined-then-deref": "advisory",
};

const SEVERITY_SCHEMA = { enum: ["error", "advisory", "off"] };

const MESSAGES = {
  "defined-by-type":
    "{{prefix}}Assertion cannot fail: the checked value's type excludes undefined. Assert on a concrete value or behavior instead.",
  "same-value":
    "{{prefix}}Assertion cannot fail: it compares a literal or the same value against itself. Assert on the behavior under test instead.",
  "truthy-by-type":
    "{{prefix}}Assertion cannot fail: the checked value's type is always truthy. Assert on a concrete property or outcome instead.",
  "non-negative-bound":
    "{{prefix}}Assertion cannot fail: '.{{property}}' is never negative, so this lower bound always passes. Assert a stricter bound or concrete length/size instead.",
  "nullish-membership":
    "{{prefix}}Assertion accepts a nullish fallback alongside concrete values, so a missing result still passes. Assert the expected outcome directly instead.",
  "nullish-disjunction":
    "{{prefix}}Assertion disjunction passes whenever the checked value is nullish. Assert the concrete expected value or branch explicitly instead.",
  "throwing-query":
    "{{prefix}}Testing Library '{{query}}' already throws when nothing matches. Assert on visible content, attributes, or state instead.",
  unanalyzable:
    "{{prefix}}Cannot verify whether this local query or expect helper makes the assertion redundant. Use a direct Testing Library query and framework expect to make the assertion analyzable.",
  "discarded-locator":
    "{{prefix}}Playwright locator is created and discarded without asserting or acting on it. Await an assertion or action on the locator.",
  "defined-then-deref":
    "{{prefix}}Redundant defined check: a subsequent assertion already dereferences this value. Remove the extra toBeDefined() check or narrow with an explicit guard.",
};

const RULE_META = {
  type: "problem",
  fixable: "code",
  docs: {
    description: "disallow assertions that cannot fail",
    recommended: false,
  },
  schema: [
    {
      type: "object",
      properties: {
        severities: {
          type: "object",
          properties: Object.fromEntries(
            Object.keys(DEFAULT_SEVERITIES).map((code) => [code, SEVERITY_SCHEMA]),
          ),
          additionalProperties: false,
        },
        jestDomSetup: { type: "boolean" },
        report: { enum: ["all", "error", "advisory"] },
      },
      additionalProperties: false,
    },
  ],
  messages: MESSAGES,
};

module.exports = { DEFAULT_SEVERITIES, RULE_META };
