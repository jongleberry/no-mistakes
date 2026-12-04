"use strict";

const { isFunction, unwrapExpression } = require("./async-ast");
const { localFunction } = require("./async-consumer-local-proof");
const { resolveVariable, stableConstInitializer } = require("./async-target-bindings");
const { isDefinitelyUndefinedValue } = require("./imported-call-undefined");
const { argumentAt } = require("./logical-call");
const { navigationMemberName, valueOf, bindArgument } = require("./playwright-navigation-bindings");
const { callMemory } = require("./playwright-no-voided-locator-calls");
const { patternKey, staticString } = require("./playwright-static-call-alias");

const LOCATOR_CREATORS = new Set([
  "locator",
  "frameLocator",
  "getByAltText",
  "getByLabel",
  "getByPlaceholder",
  "getByRole",
  "getByTestId",
  "getByText",
  "getByTitle",
]);
const LOCATOR_CHAINS = new Set([
  "filter",
  "first",
  "last",
  "nth",
  "and",
  "or",
  "contentFrame",
  "owner",
  "describe",
]);

function assignedAfterBinding(variable) {
  return variable.references.some((reference) => reference.isWrite() && !reference.init);
}

function propertyAssigned(variable, member) {
  return variable.references.some((reference) => {
    const access = reference.identifier.parent;
    if (access?.type !== "MemberExpression" || access.object !== reference.identifier) return false;
    const assignment = access.parent;
    if (assignment?.type !== "AssignmentExpression" || assignment.left !== access) return false;
    if (access.computed) return true;
    return access.property.name === member;
  });
}

function returnedExpression(fn) {
  if (fn.body.type !== "BlockStatement") return fn.body;
  const statements = fn.body.body;
  const last = statements.at(-1);
  if (
    last?.type === "ReturnStatement" &&
    statements
      .slice(0, -1)
      .every((node) => node.type === "VariableDeclaration" && node.kind === "const")
  ) {
    return last.argument;
  }
  return null;
}

function omittedValue(param, context, parameters, active, aliases) {
  if (param?.type !== "AssignmentPattern") return { kind: "undefined" };
  return locatorValue(param.right, context, parameters, active, new Set(aliases));
}

function objectValue(node, context, bindings, active, aliases) {
  const fixtures = new Map();
  let exact = true;
  for (const property of node.properties) {
    const key =
      property.type === "Property" && property.kind === "init" && !property.method
        ? property.computed
          ? staticString(property.key, context)
          : patternKey(property)
        : null;
    if (key === null) {
      fixtures.clear();
      exact = false;
      continue;
    }
    fixtures.set(key, locatorValue(property.value, context, bindings, active, new Set(aliases)));
  }
  return { kind: "fixtures", fixtures, exact };
}

function hideWrittenProperties(variable, value) {
  if (!variable || value?.kind !== "fixtures") return value;
  for (const key of value.fixtures.keys()) {
    if (propertyAssigned(variable, key)) value.fixtures.set(key, null);
  }
  return value;
}

function destructuredMember(node, variable, context, bindings, active, aliases) {
  const def = variable?.defs.length === 1 ? variable.defs[0] : null;
  if (
    !def ||
    def.type !== "Variable" ||
    def.parent?.kind !== "const" ||
    def.node?.id?.type !== "ObjectPattern" ||
    assignedAfterBinding(variable) ||
    aliases.has(variable)
  ) {
    return undefined;
  }
  let key = null;
  for (const property of def.node.id.properties) {
    if (property?.type !== "Property") continue;
    const value =
      property.value?.type === "AssignmentPattern" ? property.value.left : property.value;
    if (value?.type === "Identifier" && value.name === node.name) key = patternKey(property);
  }
  if (!key) return undefined;
  aliases.add(variable);
  const source = locatorValue(def.node.init, context, bindings, active, aliases);
  if (source?.kind !== "fixtures" || propertyAssigned(variable, key)) return null;
  const owner = resolveVariable(unwrapExpression(def.node.init), context);
  if (owner && propertyAssigned(owner, key)) return null;
  return source.fixtures.get(key) ?? null;
}

function fromIdentifier(node, context, bindings, active, aliases) {
  const variable = resolveVariable(node, context);
  const bound = variable && !assignedAfterBinding(variable) ? bindings.get(variable) : undefined;
  if (bound) return bound;
  const destructured = destructuredMember(node, variable, context, bindings, active, aliases);
  if (destructured !== undefined) return destructured;
  const init = unwrapExpression(stableConstInitializer(node, context, aliases));
  if (init?.type === "AwaitExpression") return valueOf(node, context, bindings);
  if (init?.type === "ObjectExpression") {
    return hideWrittenProperties(variable, objectValue(init, context, bindings, active, aliases));
  }
  return locatorValue(init, context, bindings, active, aliases);
}

function callLocator(node, fn, context, bindings, active, aliases) {
  if (active.has(fn)) return null;
  const explicit = fn.params.map((_, index) => {
    const argument = argumentAt(node.arguments, index);
    if (argument === undefined) return undefined;
    if (argument === null) return null;
    if (isDefinitelyUndefinedValue(argument, context.sourceCode)) return { kind: "undefined" };
    return locatorValue(argument, context, bindings, active, new Set(aliases));
  });
  const memory = callMemory(fn, bindings, explicit);
  const stored = memory.read();
  if (stored !== undefined) return stored;
  active.add(fn);
  try {
    const returned = returnedExpression(fn);
    if (!returned) return memory.write(null);
    const parameters = new Map(bindings);
    for (const [index, param] of fn.params.entries()) {
      const supplied = explicit[index];
      const value =
        supplied === undefined || supplied?.kind === "undefined"
          ? omittedValue(param, context, parameters, active, aliases)
          : supplied;
      bindArgument(param, value, parameters, context);
    }
    return memory.write(locatorValue(returned, context, parameters, active, new Set(aliases)));
  } finally {
    active.delete(fn);
  }
}

function locatorValue(node, context, bindings, active = new Set(), aliases = new Set()) {
  node = unwrapExpression(node);
  if (node?.type === "ConditionalExpression") {
    const consequent = locatorValue(node.consequent, context, bindings, active, new Set(aliases));
    const alternate = locatorValue(node.alternate, context, bindings, active, new Set(aliases));
    return consequent?.kind === "locator" || alternate?.kind === "locator"
      ? { kind: "locator" }
      : null;
  }
  if (node?.type === "ObjectExpression")
    return objectValue(node, context, bindings, active, aliases);
  if (node?.type === "Identifier") return fromIdentifier(node, context, bindings, active, aliases);
  if (node?.type !== "CallExpression" && node?.type !== "MemberExpression") return null;
  const callee = node.type === "CallExpression" ? unwrapExpression(node.callee) : node;
  if (callee?.type === "MemberExpression") {
    const receiver = locatorValue(callee.object, context, bindings, active, aliases);
    const member = navigationMemberName(callee, context);
    if (node.type === "MemberExpression") {
      if (receiver?.kind !== "fixtures" || !member) return null;
      const owner = resolveVariable(unwrapExpression(callee.object), context);
      if (owner && propertyAssigned(owner, member)) return null;
      return receiver.fixtures.get(member) ?? null;
    }
    if (
      (receiver?.kind === "page" && LOCATOR_CREATORS.has(member)) ||
      (receiver?.kind === "locator" && (LOCATOR_CREATORS.has(member) || LOCATOR_CHAINS.has(member)))
    ) {
      return { kind: "locator" };
    }
    return null;
  }
  const fn = isFunction(callee) ? callee : localFunction(callee, context);
  if (!fn || fn.async || fn.generator) return null;
  return callLocator(node, fn, context, bindings, active, aliases);
}

module.exports = { locatorValue };
