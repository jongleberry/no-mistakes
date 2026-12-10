"use strict";

const { rule } = require("../helpers");
const { ruleSuppression } = require("../rule-suppression");
const { isFunction, unwrapExpression } = require("./async-ast");
const { isReassigned, resolveVariable } = require("./async-target-bindings");
const { patternKey } = require("./playwright-static-call-alias");
const { call, directTestFlow, imported, member } = require("./playwright-direct-test-flow");

const RULE_ID = "playwright-require-interaction";

module.exports = rule(
  {
    type: "problem",
    docs: {
      description: "require a user action in Playwright tests that navigate",
      recommended: false,
    },
    schema: [
      {
        type: "object",
        additionalProperties: false,
        properties: {
          allowTags: { type: "array", items: { type: "string" }, uniqueItems: true },
        },
      },
    ],
    messages: {
      missingAction:
        "This test navigates with page.goto but does not perform a user action. Add a click, fill, or other user action, or tag the test to opt out.",
    },
  },
  (context) => {
    const suppressed = ruleSuppression(context, RULE_ID);
    const allow = new Set(context.options[0]?.allowTags ?? ["@smoke"]);
    const candidates = [];
    const setupScopes = new Set();
    return {
      CallExpression(node) {
        if (isSetupHook(call(node)?.callee, context)) {
          const scope = context.sourceCode.getAncestors(node).findLast(isFunction);
          setupScopes.add(scope ?? context.sourceCode.ast);
          return;
        }
        const flow = directTestFlow(node, context);
        if (flow?.navigates && !flow.acts && !suppressed(node)) candidates.push(node);
      },
      "Program:exit"() {
        for (const node of candidates) {
          const suites = enclosingPlaywrightSuites(node, context);
          if (
            tagged(node, allow) ||
            suites.some((suite) => tagged(suite, allow)) ||
            hasApplicableSetup(suites, setupScopes, context)
          )
            continue;
          context.report({ node, messageId: "missingAction" });
        }
      },
    };
  },
);

function tagged(node, allow) {
  if (allow.size === 0) return false;
  const titleArgument = node.arguments[0];
  const title =
    titleArgument?.type === "TemplateLiteral" && titleArgument.expressions.length === 0
      ? titleArgument.quasis[0].value.cooked
      : titleArgument?.value;
  if (typeof title === "string" && title.split(/\s+/u).some((word) => allow.has(word))) return true;
  if (node.arguments.length !== 3) return false;
  const value = effectiveTag(node.arguments[1]);
  if (value === null) return true;
  const tags = value?.type === "ArrayExpression" ? value.elements : [value];
  return tags.some((tag) => tag?.type === "Literal" && allow.has(tag.value));
}

function effectiveTag(details) {
  if (details.type !== "ObjectExpression") return null;
  for (let index = details.properties.length - 1; index >= 0; index--) {
    const property = details.properties[index];
    if (property.type === "SpreadElement") {
      const value = effectiveTag(property.argument);
      if (value !== undefined) return value;
    } else {
      if (property.computed) return null;
      if ((property.key.name ?? property.key.value) === "tag") return property.value;
    }
  }
  return undefined;
}

function enclosingPlaywrightSuites(node, context) {
  const ancestors = context.sourceCode.getAncestors(node);
  return ancestors.filter((ancestor) => {
    const registration = call(ancestor);
    const callee = member(registration?.callee);
    if (!callee || !ancestors.includes(registration.arguments.at(-1))) return false;
    let describe = callee;
    while (describe && ["only", "serial", "parallel"].includes(describe.property.name)) {
      describe = member(describe.object);
    }
    return describe?.property.name === "describe" && imported(describe.object, "test", context);
  });
}

function hasApplicableSetup(suites, setupScopes, context) {
  return (
    setupScopes.has(context.sourceCode.ast) ||
    suites.some((suite) => {
      const callback = unwrapExpression(suite.arguments.at(-1));
      return callback.body?.type !== "BlockStatement" || setupScopes.has(callback);
    })
  );
}

function isSetupHook(callee, context) {
  const direct = member(callee);
  if (direct) {
    return isSetupName(direct.property.name) && imported(direct.object, "test", context);
  }
  if (callee?.type !== "Identifier") return false;
  const def = resolveVariable(callee, context)?.defs[0];
  if (def?.type !== "Variable" || def.node.id.type !== "ObjectPattern") return false;
  return (
    imported(def.node.init, "test", context) &&
    !isReassigned(callee, context) &&
    def.node.id.properties.some(
      (property) =>
        property.type === "Property" &&
        property.value.type === "Identifier" &&
        property.value.name === callee.name &&
        isSetupName(patternKey(property)),
    )
  );
}

function isSetupName(name) {
  return name === "beforeEach" || name === "beforeAll";
}
