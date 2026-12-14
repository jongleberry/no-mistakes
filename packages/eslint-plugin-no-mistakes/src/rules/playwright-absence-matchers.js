"use strict";

const { unwrapExpression } = require("./async-ast");
const { LOCATOR_MATCHERS } = require("./playwright-locator-catalog");
const { expectOrigin } = require("./playwright-navigation-bindings");

// toHaveURL is intentionally excluded because a URL match alone does not prove the UI rendered.
const PAGE_UI_MATCHERS = new Set(["toHaveTitle", "toHaveScreenshot", "toMatchAriaSnapshot"]);

function isZeroLiteral(node) {
  let target = unwrapExpression(node);
  if (target?.type === "UnaryExpression" && (target.operator === "+" || target.operator === "-")) {
    target = unwrapExpression(target.argument);
  }
  return target?.type === "Literal" && target.value === 0;
}

function optionBoolean(node, key, propertyKey) {
  const object = unwrapExpression(node);
  if (object?.type !== "ObjectExpression") return null;
  for (let index = object.properties.length - 1; index >= 0; index -= 1) {
    const property = object.properties[index];
    if (property.type === "SpreadElement") return null;
    if (propertyKey(property) === key) {
      const value = unwrapExpression(property.value);
      return value?.type === "Literal" && typeof value.value === "boolean" ? value.value : null;
    }
  }
  return null;
}

function classifyPresenceMatcher(matcher, optionKey, negated, args, propertyKey) {
  const expected = optionBoolean(args[0], optionKey, propertyKey) !== false;
  const absence = negated ? expected : !expected;
  if (!absence) return { kind: "positive" };
  return {
    kind: "absence",
    label: negated ? `not.${matcher}()` : `${matcher}({ ${optionKey}: false })`,
  };
}

function createAssertionClassifier(context, modules, memberKey, propertyKey) {
  return function classifyAssertion(callNode) {
    const callee = unwrapExpression(callNode.callee);
    if (callee.type !== "MemberExpression") return null;
    const matcher = memberKey(callee);
    if (!matcher) return null;

    let negated = false;
    let asyncModifier = false;
    let target = unwrapExpression(callee.object);
    while (target.type === "MemberExpression") {
      const key = memberKey(target);
      if (key === "not") {
        negated = !negated;
        target = unwrapExpression(target.object);
      } else if (key === "resolves" || key === "rejects") {
        asyncModifier = true;
        target = unwrapExpression(target.object);
      } else {
        break;
      }
    }
    if (target.type !== "CallExpression") return null;
    if (expectOrigin(target.callee, context, new Set(), modules) !== "playwright") return null;

    if (asyncModifier) return { kind: "neutral" };
    const expectCallee = unwrapExpression(target.callee);
    if (expectCallee.type === "MemberExpression" && memberKey(expectCallee) === "poll") {
      return { kind: "positive" };
    }
    if (matcher === "toPass" && !negated) {
      return { kind: "retry", callback: target.arguments[0] };
    }
    if (matcher === "toHaveCount") {
      return !negated && isZeroLiteral(callNode.arguments[0])
        ? { kind: "absence", label: "toHaveCount(0)" }
        : { kind: "positive" };
    }
    if (matcher === "toBeHidden") {
      return negated ? { kind: "positive" } : { kind: "absence", label: "toBeHidden()" };
    }
    if (matcher === "toBeVisible") {
      return classifyPresenceMatcher(matcher, "visible", negated, callNode.arguments, propertyKey);
    }
    if (matcher === "toBeAttached") {
      return classifyPresenceMatcher(matcher, "attached", negated, callNode.arguments, propertyKey);
    }
    return LOCATOR_MATCHERS.has(matcher) || PAGE_UI_MATCHERS.has(matcher)
      ? { kind: "positive" }
      : { kind: "neutral" };
  };
}

module.exports = { createAssertionClassifier };
