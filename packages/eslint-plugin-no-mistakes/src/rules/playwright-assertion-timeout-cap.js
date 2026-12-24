"use strict";

const { LOCATOR_MATCHERS } = require("./playwright-locator-catalog");
const { rule } = require("../helpers");
const { ruleSuppression } = require("../rule-suppression");
const { unwrapExpression } = require("./async-ast");
const { isReassigned } = require("./async-target-bindings");
const { importSpecifierName } = require("./async-target-sources");
const {
  admitsPlaywrightModule,
  reportUnanalyzable,
  resolveModuleBinding,
} = require("./module-binding");
const { staticNumber } = require("./playwright-static-number");
const { invokedCall, memberName, patternKey, variableFor } = require("./playwright-static-call");

const DEFAULT_MAX_TIMEOUT_MS = 10000;
const TIMEOUT_MATCHERS = new Set([
  ...LOCATOR_MATCHERS,
  "configure",
  "poll",
  "toBeOK",
  "toHaveScreenshot",
  "toHaveTitle",
  "toHaveURL",
  "toMatchAriaSnapshot",
]);
const PLAYWRIGHT_PATH_PATTERN =
  /(?:^|[/\\])(?:e2e|playwright)(?:[/\\]|$)|(?:^|[/\\])e2e\.(?:spec|test)\.[cm]?[jt]sx?$|\.pw\.(?:spec|test)\.[cm]?[jt]sx?$/;

function isPlaywrightPath(filename) {
  return PLAYWRIGHT_PATH_PATTERN.test(filename.replace(/\\/g, "/"));
}

function isUnreadSource(source) {
  return (
    typeof source === "string" &&
    (source.startsWith(".") || source.startsWith("/") || source.startsWith("file:"))
  );
}

function expectFact(fact) {
  if (!fact) return null;
  if (fact.status === "opaque") return "opaque";
  if (fact.source === "@playwright/test") {
    if (fact.status === "namespace") return false;
    return fact.exported === "expect";
  }
  // Another package falls through so a local name of expect still counts.
  if (!isUnreadSource(fact.source)) return null;
  // Exported name expect falls through to the local-name check below.
  if (fact.status === "export" && fact.exported === "expect") return null;
  return "opaque";
}

function constIdentifierAlias(node, context) {
  const defs = variableFor(node, context)?.defs;
  const declarator = defs?.length === 1 && defs[0].type === "Variable" ? defs[0].node : null;
  const init = unwrapExpression(declarator?.init);
  return (
    declarator?.parent?.kind === "const" &&
    declarator.id?.type === "Identifier" &&
    init?.type === "Identifier"
  );
}

function followAlias(node, context, expectNames, seen) {
  const variable = variableFor(node, context);
  const def = variable?.defs.length === 1 ? variable.defs[0] : null;
  if (!def || def.type !== "Variable" || !def.node?.init || seen.has(variable)) return null;
  if (isReassigned(node, context)) return null;
  seen.add(variable);
  return expectRoot(def.node.init, context, expectNames, seen);
}

function expectRoot(node, context, expectNames, seen = new Set()) {
  node = unwrapExpression(node);
  if (!node) return false;
  if (node.type === "CallExpression") return expectRoot(node.callee, context, expectNames, seen);
  if (node.type === "MemberExpression") {
    const fact = expectFact(resolveModuleBinding(node, context, new Set()));
    if (fact !== null && fact !== false) return fact;
    if (memberName(node) === "expect") return namespaceExpect(node.object, context);
    return expectRoot(node.object, context, expectNames, seen);
  }
  if (node.type !== "Identifier") return false;
  const resolved = resolveModuleBinding(node, context, new Set());
  const fact = expectFact(resolved);
  if (fact !== null && fact !== false) return fact;
  if (fact === false) return false;
  if (!resolved || constIdentifierAlias(node, context)) {
    const followed = followAlias(node, context, expectNames, seen);
    if (followed !== null && (!resolved || followed !== false)) return followed;
  }
  const variable = variableFor(node, context);
  const named = expectNames.has(node.name) || node.name === "expect";
  if (!named) return false;
  if (!variable || variable.defs.length === 0) return true;
  if (variable.defs[0]?.type === "ImportBinding") return true;
  return resolved?.status === "export" && resolved.exported === "expect";
}

function namespaceExpect(node, context) {
  const fact = resolveModuleBinding(node, context, new Set());
  if (fact?.status === "opaque" || (fact && isUnreadSource(fact.source))) return "opaque";
  return fact?.status === "namespace" && fact.source === "@playwright/test";
}

// `test.describe` and many other objects have a `configure` with a timeout of their own, so an
// object that is not proven to be `expect` is not judged.
function configuresExpect(node, context, expectNames) {
  const receiver = unwrapExpression(node);
  const direct = receiver.type === "Identifier" || memberName(receiver) === "expect";
  return direct && expectRoot(receiver, context, expectNames) === true;
}

function propertyName(node) {
  if (typeof node.name === "string" && node.type !== "Literal") return node.name;
  return patternKey({ type: "Property", computed: true, key: node });
}

module.exports = Object.assign(
  rule(
    {
      type: "problem",
      docs: { description: "cap Playwright assertion timeouts", recommended: false },
      schema: [
        {
          type: "object",
          properties: {
            max: { type: "number" },
            unanalyzable: { enum: ["finding", "ignore"] },
          },
          additionalProperties: false,
        },
      ],
      messages: {
        timeout:
          "Assertion timeout must not exceed {{max}} ms. Increase the test timeout or fix the slow condition instead.",
        unanalyzable:
          "Cannot tell whether this assertion is Playwright expect. Import or require @playwright/test with a static name so the timeout cap can be checked.",
      },
    },
    (context) => {
      const suppressed = ruleSuppression(context, "playwright-assertion-timeout-cap");
      const option = context.options[0] ?? {};
      const max = option.max ?? DEFAULT_MAX_TIMEOUT_MS;
      const surfaceOpaque = reportUnanalyzable(option);
      let isPlaywrightFile = isPlaywrightPath(context.filename);
      const expectNames = new Set(["expect"]);
      const pending = [];
      function admit(node) {
        if (admitsPlaywrightModule(node, context)) isPlaywrightFile = true;
      }
      function checkAssertion(node) {
        if (suppressed(node)) return;
        const invoked = invokedCall(node);
        if (!invoked || invoked.callee?.type !== "MemberExpression") return;
        const method = memberName(invoked.callee);
        if (!TIMEOUT_MATCHERS.has(method)) return;
        const receiver = invoked.callee.object;
        if (method === "configure" && !configuresExpect(receiver, context, expectNames)) return;
        const root = expectRoot(receiver, context, expectNames);
        const options = unwrapExpression(invoked.arguments.at(-1));
        const timeout =
          options?.type === "ObjectExpression"
            ? options.properties.find(
                (property) => property.type === "Property" && patternKey(property) === "timeout",
              )
            : undefined;
        if (root === "opaque") {
          if (surfaceOpaque && timeout) context.report({ node, messageId: "unanalyzable" });
          return;
        }
        if (!root || !timeout) return;
        if (staticNumber(timeout.value, context) > max) {
          context.report({ node, messageId: "timeout", data: { max } });
        }
      }
      return {
        ImportDeclaration(node) {
          admit(node);
          if (node.source.value !== "@playwright/test") return;
          for (const specifier of node.specifiers) {
            if (specifier.type !== "ImportSpecifier" || !specifier.local?.name) continue;
            if (importSpecifierName(specifier) === "expect") expectNames.add(specifier.local.name);
          }
        },
        TSImportEqualsDeclaration: admit,
        VariableDeclarator: admit,
        ExpressionStatement: admit,
        CallExpression(node) {
          pending.push(node);
        },
        "Program:exit"() {
          if (!isPlaywrightFile) return;
          for (const node of pending) checkAssertion(node);
        },
      };
    },
  ),
  { __test: { propertyName } },
);
