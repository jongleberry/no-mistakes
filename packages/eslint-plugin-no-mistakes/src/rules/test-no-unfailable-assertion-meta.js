"use strict";

const DEFAULT_SEVERITIES = {
  "defined-by-type": "error",
  "same-value": "error",
  "truthy-by-type": "error",
  "non-negative-bound": "error",
  "nullish-membership": "error",
  "nullish-disjunction": "error",
  "render-container-in-document": "error",
  "null-returning-query": "error",
  "constructed-instanceof": "error",
  "resolves-not-to-throw": "error",
  "same-call": "advisory",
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
  "render-container-in-document":
    "{{prefix}}Testing Library render() always attaches 'container' to the document. Assert on rendered child content or queries instead.",
  "null-returning-query": "{{prefix}}'{{query}}' {{detail}}",
  "constructed-instanceof":
    "{{prefix}}Assertion cannot fail: a freshly constructed instance always satisfies this instanceof check. Assert on behavior or values returned by the code under test instead.",
  "resolves-not-to-throw":
    "{{prefix}}'.resolves.not.toThrow()' always passes when the resolved value is not a function; it only checks that the promise resolves. Assert on the resolved value (for example '.resolves.toBeUndefined()') or side effect instead.",
  "same-call":
    "{{prefix}}Assertion compares the same call against itself. If verifying memoization, suppress with a reason; otherwise compare against an independent expected value.",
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

function isDefinedCheck(assertion) {
  return (
    (!assertion.negated && assertion.matcher === "toBeDefined") ||
    (assertion.negated && assertion.matcher === "toBeUndefined")
  );
}

function isTruthyCheck(assertion) {
  return (
    (!assertion.negated && assertion.matcher === "toBeTruthy") ||
    (assertion.negated && assertion.matcher === "toBeFalsy")
  );
}

function isThrowingQueryMatcher(assertion) {
  return (
    isDefinedCheck(assertion) ||
    isTruthyCheck(assertion) ||
    (assertion.negated && assertion.matcher === "toBeNull")
  );
}

function isCollectionQuery(query) {
  return (
    query === "querySelectorAll" ||
    query.startsWith("getElementsBy") ||
    query.startsWith("queryAllBy")
  );
}

function nullQueryMessageData(query) {
  if (isCollectionQuery(query)) {
    return {
      query,
      detail:
        "always returns a collection (never null or undefined), so checking definedness cannot fail. Assert '.toHaveLength(...)' or check concrete items instead.",
    };
  }
  return {
    query,
    detail:
      "returns null when nothing matches (never undefined), so checking definedness cannot fail. Assert '.not.toBeNull()' or check concrete content instead.",
  };
}

module.exports = {
  DEFAULT_SEVERITIES,
  RULE_META,
  isDefinedCheck,
  isThrowingQueryMatcher,
  isTruthyCheck,
  nullQueryMessageData,
};
