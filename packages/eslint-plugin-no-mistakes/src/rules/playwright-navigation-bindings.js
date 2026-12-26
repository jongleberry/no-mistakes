"use strict";

const { isNavigationLocator } = require("./playwright-locator-catalog");
const { isFunction, unwrapExpression } = require("./async-ast");
const { isDefinitelyUndefinedValue } = require("./imported-call-undefined");
const { staticString } = require("./playwright-static-call-alias");
const { localFunction } = require("./async-consumer-local-proof");
const { resolveVariable, stableConstInitializer } = require("./async-target-bindings");
const { resolveModuleBinding } = require("./module-binding");
const { memberName, patternKey } = require("./playwright-static-call");

const INPUT_DEVICES = new Set(["keyboard", "mouse", "touchscreen"]);
const DEFAULT_PLAYWRIGHT_MODULES = new Set(["@playwright/test"]);

function navigationMemberName(node, context) {
  const target = unwrapExpression(node);
  if (target?.type !== "MemberExpression") return null;
  if (!target.computed) return memberName(target);
  return staticString(target.property, context);
}

function variableFor(node, context) {
  const variable = resolveVariable(node, context);
  return variable && !variable.references.some((ref) => ref.isWrite() && !ref.init)
    ? variable
    : null;
}

function fixtureBindings(fn, context, pageCallbacks = []) {
  const bindings = new Map();
  const fixtures = new Map([
    ["page", { kind: "page", page: fn }],
    ["context", { kind: "context" }],
    ["browser", { kind: "browser" }],
  ]);
  for (const name of pageCallbacks) {
    if (!fixtures.has(name)) fixtures.set(name, { kind: "pageCallback" });
  }
  bindArgument(fn.params[0], { kind: "fixtures", fixtures }, bindings, context);
  return bindings;
}

function bindArgument(param, value, bindings, context) {
  if (param?.type === "AssignmentPattern") param = param.left;
  if (param?.type === "Identifier") {
    const variable = variableFor(param, context);
    if (variable && value) bindings.set(variable, value);
  } else if (param?.type === "ObjectPattern" && value?.kind === "fixtures") {
    for (const property of param.properties) {
      if (property.type === "Property") {
        const key = property.computed ? staticString(property.key, context) : patternKey(property);
        const missing = value.exact && key !== null && !value.fixtures.has(key);
        const supplied = value.fixtures.get(key);
        const target = property.value;
        const selected =
          (missing || supplied?.kind === "undefined") && target.type === "AssignmentPattern"
            ? valueOf(target.right, context, bindings)
            : supplied;
        bindArgument(target, selected, bindings, context);
      }
    }
  }
}

function valueOf(node, context, bindings, seen = new Set()) {
  node = unwrapExpression(node);
  if (isDefinitelyUndefinedValue(node, context.sourceCode)) return { kind: "undefined" };
  if (node?.type === "ObjectExpression") {
    const fixtures = new Map();
    let exact = true;
    for (const property of node.properties) {
      const key =
        property.type === "Property"
          ? property.computed
            ? staticString(property.key, context)
            : patternKey(property)
          : null;
      if (key === null) {
        fixtures.clear();
        exact = false;
      } else {
        const value =
          property.kind === "init" && !property.method
            ? valueOf(property.value, context, bindings, new Set(seen))
            : null;
        fixtures.set(key, value);
      }
    }
    return { kind: "fixtures", fixtures, exact };
  }
  if (node?.type === "Identifier") {
    const variable = variableFor(node, context);
    if (bindings.has(variable)) return bindings.get(variable);
    const init = unwrapExpression(stableConstInitializer(node, context, seen));
    if (init?.type === "ObjectExpression") return null;
    if (init?.type === "AwaitExpression") {
      const call = unwrapExpression(init.argument);
      if (call?.type === "CallExpression" && !call.optional && !call.callee.optional) {
        const receiver = valueOf(call.callee.object, context, bindings, seen);
        const method = memberName(call.callee);
        if (method === "newPage" && ["context", "browser"].includes(receiver?.kind)) {
          return { kind: "page", page: variable };
        }
        if (method === "newContext" && receiver?.kind === "browser") return { kind: "context" };
      }
    }
    return valueOf(init, context, bindings, seen);
  }
  if (node?.type === "MemberExpression" && !node.optional) {
    const receiver = valueOf(node.object, context, bindings, seen);
    const member = receiver?.page ? navigationMemberName(node, context) : memberName(node);
    if (receiver?.kind === "fixtures") return receiver.fixtures.get(member);
    if (receiver?.kind === "page" && INPUT_DEVICES.has(member)) {
      return { kind: "input", page: receiver.page, device: member };
    }
    return null;
  }
  if (node?.type === "CallExpression" && !node.optional && !node.callee.optional) {
    const receiver = valueOf(node.callee.object, context, bindings, seen);
    const method = receiver?.page ? navigationMemberName(node.callee, context) : null;
    if (isNavigationLocator(method, receiver?.kind)) {
      return { kind: "locator", page: receiver.page };
    }
  }
  return null;
}

function expectOrigin(node, context, seen = new Set(), modules = DEFAULT_PLAYWRIGHT_MODULES) {
  node = unwrapExpression(node);
  const fact = resolveModuleBinding(node, context, new Set(), {
    remaining: Infinity,
    computedName: staticString,
  });
  if (fact?.status === "export") {
    if (!modules.has(fact.source)) return "opaque";
    return fact.exported === "expect" ? "playwright" : null;
  }
  const member = navigationMemberName(node, context);
  if (member === "soft" || member === "poll") {
    return expectOrigin(node.object, context, seen, modules);
  }
  if (
    node?.type === "CallExpression" &&
    ["configure", "extend"].includes(navigationMemberName(node.callee, context))
  ) {
    return expectOrigin(unwrapExpression(node.callee).object, context, seen, modules);
  }
  const variable = node?.type === "Identifier" ? variableFor(node, context) : null;
  const def =
    variable && !seen.has(variable) && variable.defs.length === 1 ? variable.defs[0] : null;
  if (def?.type !== "Variable" || def.node?.id?.type !== "Identifier" || !def.node.init)
    return null;
  seen.add(variable);
  return expectOrigin(def.node.init, context, seen, modules);
}

function identityCallback(node, context) {
  const seen = new Set();
  node = unwrapExpression(node);
  while (node?.type === "Identifier") {
    node = unwrapExpression(stableConstInitializer(node, context, seen));
  }
  if (node?.type !== "CallExpression" || node.optional || node.arguments.length !== 1) return null;
  const callee = unwrapExpression(node.callee);
  const wrapper = isFunction(callee) ? callee : localFunction(callee, context);
  if (wrapper?.async || wrapper?.generator || wrapper?.params.length !== 1) return null;
  const [param] = wrapper.params;
  if (param.type !== "Identifier") return null;
  const body = wrapper.body;
  const returned =
    body.type === "BlockStatement" &&
    body.body.length === 1 &&
    body.body[0].type === "ReturnStatement"
      ? body.body[0].argument
      : body;
  const value = unwrapExpression(returned);
  if (value?.type !== "Identifier" || value.name !== param.name) return null;
  const argument = unwrapExpression(node.arguments[0]);
  return isFunction(argument) ? argument : localFunction(argument, context);
}

function opaqueArgumentPages(call, context, bindings) {
  if (!resolveModuleBinding(call.callee, context)?.source) return [];
  return call.arguments
    .flatMap((argument) => {
      const value = valueOf(argument, context, bindings);
      return value?.kind === "fixtures" ? [...value.fixtures.values()] : [value];
    })
    .map((value) => value?.page)
    .filter(Boolean);
}

module.exports = {
  navigationMemberName,
  bindArgument,
  expectOrigin,
  fixtureBindings,
  identityCallback,
  opaqueArgumentPages,
  valueOf,
};
