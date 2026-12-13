"use strict";

const { unwrapExpression } = require("./async-ast");
const { isReassigned, resolveVariable, staticImportSource } = require("./async-target-bindings");
const { registrarRequireSource } = require("./playwright-import-registrar");
const { LOCATOR_MATCHERS } = require("./playwright-locator-catalog");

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

function destructuredPropertyKey(pattern, name, propertyKey) {
  const match = pattern.properties.find((property) => {
    if (property.type !== "Property") return false;
    const target =
      property.value.type === "AssignmentPattern" ? property.value.left : property.value;
    return target.type === "Identifier" && target.name === name;
  });
  return match ? propertyKey(match) : null;
}

function singleStableDef(target, context, seen) {
  if (target.type !== "Identifier") return null;
  const variable = resolveVariable(target, context);
  if (
    !variable ||
    seen.has(variable) ||
    variable.defs.length !== 1 ||
    isReassigned(target, context)
  ) {
    return null;
  }
  return { variable, def: variable.defs[0] };
}

function isPlaywrightNamespace(node, context, modules, seen = new Set()) {
  const target = unwrapExpression(node);
  if (target.type === "CallExpression") {
    const source = registrarRequireSource(target, context, false);
    return Boolean(source && modules.has(source));
  }
  const found = singleStableDef(target, context, seen);
  if (!found) return false;
  const { variable, def } = found;
  if (def.type === "ImportBinding") {
    const source = staticImportSource(def);
    return Boolean(source && modules.has(source) && def.node.type === "ImportNamespaceSpecifier");
  }
  if (def.type === "Variable" && def.node.id.type === "Identifier" && def.node.init) {
    const next = new Set(seen);
    next.add(variable);
    return isPlaywrightNamespace(def.node.init, context, modules, next);
  }
  return false;
}

function isPlaywrightExpect(node, context, modules, memberKey, propertyKey, seen = new Set()) {
  const target = unwrapExpression(node);
  if (target.type === "MemberExpression") {
    const key = memberKey(target);
    if (key === "soft" || key === "poll") {
      return isPlaywrightExpect(target.object, context, modules, memberKey, propertyKey, seen);
    }
    return key === "expect" && isPlaywrightNamespace(target.object, context, modules, seen);
  }
  if (target.type === "CallExpression") {
    const callee = unwrapExpression(target.callee);
    const key = callee.type === "MemberExpression" ? memberKey(callee) : null;
    return (
      (key === "configure" || key === "extend") &&
      isPlaywrightExpect(callee.object, context, modules, memberKey, propertyKey, seen)
    );
  }
  const found = singleStableDef(target, context, seen);
  if (!found) return false;
  const { variable, def } = found;
  if (def.type === "ImportBinding") {
    const source = staticImportSource(def);
    return Boolean(
      source &&
      modules.has(source) &&
      def.node.type === "ImportSpecifier" &&
      (def.node.imported.name ?? def.node.imported.value) === "expect",
    );
  }
  if (def.type === "Variable" && def.node.init) {
    const next = new Set(seen);
    next.add(variable);
    if (def.node.id.type === "Identifier") {
      return isPlaywrightExpect(def.node.init, context, modules, memberKey, propertyKey, next);
    }
    if (def.node.id.type === "ObjectPattern") {
      return (
        destructuredPropertyKey(def.node.id, target.name, propertyKey) === "expect" &&
        isPlaywrightNamespace(def.node.init, context, modules, next)
      );
    }
  }
  return false;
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
    if (!isPlaywrightExpect(target.callee, context, modules, memberKey, propertyKey)) return null;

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
