"use strict";

const { unwrapExpression } = require("./async-ast");
const { resolveVariable, stableConstInitializer } = require("./async-target-bindings");
const { resolveModuleBinding } = require("./module-binding");
const { resolveImportedExpect } = require("./playwright-navigation-expect-reexports");
const { memberName, patternKey } = require("./playwright-static-call");

const INPUT_DEVICES = new Set(["keyboard", "mouse", "touchscreen"]);
const LOCATORS = new Set([
  "locator",
  "frameLocator",
  "getByAltText",
  "getByLabel",
  "getByPlaceholder",
  "getByRole",
  "getByTestId",
  "getByText",
  "getByTitle",
  "filter",
  "first",
  "last",
  "nth",
  "and",
  "or",
  "contentFrame",
  "owner",
]);

function variableFor(node, context) {
  const variable = resolveVariable(node, context);
  return variable && !variable.references.some((ref) => ref.isWrite() && !ref.init)
    ? variable
    : null;
}

function fixtureBindings(fn, context) {
  const bindings = new Map();
  const fixtures = new Map([
    ["page", { kind: "page", page: fn }],
    ["context", { kind: "context" }],
    ["browser", { kind: "browser" }],
  ]);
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
        bindArgument(property.value, value.fixtures.get(patternKey(property)), bindings, context);
      }
    }
  }
}

function valueOf(node, context, bindings, seen = new Set()) {
  node = unwrapExpression(node);
  if (node?.type === "Identifier") {
    const variable = variableFor(node, context);
    if (bindings.has(variable)) return bindings.get(variable);
    const init = unwrapExpression(stableConstInitializer(node, context, seen));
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
    const member = memberName(node);
    if (receiver?.kind === "fixtures") return receiver.fixtures.get(member);
    if (receiver?.kind === "page" && INPUT_DEVICES.has(member)) {
      return { kind: "input", page: receiver.page };
    }
    return null;
  }
  if (node?.type === "CallExpression" && !node.optional && !node.callee.optional) {
    const method = memberName(node.callee);
    if (LOCATORS.has(method)) {
      const receiver = valueOf(node.callee.object, context, bindings, seen);
      if (receiver?.page) return { kind: "locator", page: receiver.page };
    }
  }
  return null;
}

function isExpect(node, context, seen = new Set(), imports = null, moduleSeen = new Set()) {
  node = unwrapExpression(node);
  if (!node) return false;
  const fact = resolveModuleBinding(node, context);
  if (fact?.status === "export") {
    if (fact.source === "@playwright/test") return fact.exported === "expect";
    return resolveImportedExpect(fact, context, imports, moduleSeen, isExpect);
  }
  if (memberName(node) === "soft" && !node.optional) {
    return isExpect(node.object, context, seen, imports, moduleSeen);
  }
  if (
    node?.type === "CallExpression" &&
    !node.optional &&
    !node.callee.optional &&
    ["configure", "extend"].includes(memberName(node.callee))
  ) {
    return isExpect(unwrapExpression(node.callee).object, context, seen, imports, moduleSeen);
  }
  const init = stableConstInitializer(node, context, seen);
  return init ? isExpect(init, context, seen, imports, moduleSeen) : false;
}

module.exports = { bindArgument, fixtureBindings, isExpect, valueOf };
