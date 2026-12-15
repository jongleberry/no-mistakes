"use strict";

const { rule } = require("../helpers");
const { ruleSuppression } = require("../rule-suppression");
const { literalString } = require("./ast-property-name");
const { findContainingFunction, unwrapExpression } = require("./async-ast");
const { createBrowserBindings } = require("./playwright-browser-bindings");
const { fixtureBindings } = require("./playwright-navigation-bindings");
const { locatorValue } = require("./playwright-no-voided-locator-value");
const { memberName } = require("./test-message-expect");

function chord(node) {
  const parts = literalString(node)?.split("+");
  return parts?.slice(0, -1).includes("Meta");
}

function keyArgument(call, context, fixtures) {
  const bindings = new Map();
  for (let fn = findContainingFunction(call); fn; fn = findContainingFunction(fn)) {
    for (const [variable, value] of fixtures.get(fn) ?? []) bindings.set(variable, value);
  }
  const receiver = unwrapExpression(unwrapExpression(call.callee).object);
  if (
    memberName(receiver) === "keyboard" &&
    locatorValue(receiver.object, context, bindings)?.kind === "page"
  )
    return call.arguments[0];
  const kind = locatorValue(receiver, context, bindings)?.kind;
  if (kind === "page") return call.arguments[1];
  if (kind === "locator") return call.arguments[0];
}

module.exports = rule(
  {
    type: "problem",
    docs: { description: "prefer portable Playwright key chords", recommended: false },
    schema: [
      {
        type: "object",
        additionalProperties: false,
        properties: {
          registrationPackages: {
            type: "array",
            items: { type: "string", minLength: 1 },
            uniqueItems: true,
          },
        },
      },
    ],
    messages: { portable: "Use ControlOrMeta instead of Meta in portable Playwright shortcuts." },
  },
  (context) => {
    const suppressed = ruleSuppression(context, "playwright-no-meta-chord");
    if (suppressed.file) return {};
    const modules = new Set(context.options[0]?.registrationPackages ?? ["@playwright/test"]);
    const { extractCallTarget } = createBrowserBindings(context, modules, { navigation: true });
    const fixtures = new Map();
    const presses = [];
    return {
      CallExpression(node) {
        const target = extractCallTarget(node);
        if (target?.kind === "fn") fixtures.set(target.fn, fixtureBindings(target.fn, context));
        if (memberName(node.callee) === "press" && node.arguments.slice(0, 2).some(chord))
          presses.push(node);
      },
      "Program:exit"() {
        for (const call of presses) {
          const key = keyArgument(call, context, fixtures);
          if (chord(key) && !suppressed(call) && !suppressed(key))
            context.report({ node: key, messageId: "portable" });
        }
      },
    };
  },
);
