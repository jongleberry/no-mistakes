"use strict";

const { unwrapExpression } = require("./async-ast");
const { localFunction } = require("./async-consumer-local-proof");
const { resolveVariable, stableConstInitializer } = require("./async-target-bindings");
const { freshCall, freshInstance, freshResult } = require("./test-no-shared-state-calls");
const { propertyName } = require("./test-no-shared-state-callees");
const { memberKey } = require("./test-no-shared-state-helpers");
const { ANYWHERE, below, contains } = require("./test-no-shared-state-paths");
const { freshWrites } = require("./test-no-shared-state-writes");

const MAX_STEPS = 2000;
const PRIMITIVES = new Set(["BinaryExpression", "Literal", "TemplateLiteral", "UnaryExpression"]);

function freshObject(value, path, state) {
  if (path.length === 0) return true;
  const key = path[0] === ANYWHERE ? null : path[0];
  // What a getter returns is unknown.
  const freshProperty = (property) =>
    property.kind === "init" && state.isFresh(property.value, below(path, 1), state);
  for (const property of value.properties.toReversed()) {
    if (property.type === "SpreadElement") {
      if (!state.isFresh(property, path, state)) return false;
      continue;
    }
    const name = property.computed ? null : propertyName(property.key);
    if (name !== null && name === key) return freshProperty(property);
    if ((name === null || key === null) && !freshProperty(property)) return false;
  }
  return true;
}

function freshArray(value, path, state) {
  if (path.length === 0) return true;
  return value.elements.every(
    (element) =>
      !element ||
      state.isFresh(element, element.type === "SpreadElement" ? path : below(path, 1), state),
  );
}

// Is every default between a pattern's name and its declaration new, as in `{ user = admin }`?
function freshDefaults(def, path, state) {
  for (let node = def.name; node !== def.node; node = node.parent)
    if (node.type === "AssignmentPattern" && !state.isFresh(node.right, path, state)) return false;
  return true;
}

function freshVariable(def, path, state) {
  const { init } = def.node;
  const loop = def.parent.parent;
  if (loop.type === "ForOfStatement" && loop.left === def.parent)
    return state.isFresh(loop.right, [null, ...path], state);
  const from = def.node.id.type === "Identifier" ? [] : [null];
  return state.isFresh(init, [...from, ...path], state);
}

function freshIdentifier(node, path, state) {
  if (node.name === "undefined") return true;
  const { context, given, scope, seen } = state;
  const constant = unwrapExpression(stableConstInitializer(node, context, new Set()));
  if (PRIMITIVES.has(constant?.type)) return true;
  const variable = resolveVariable(node, context);
  const def = variable?.defs.length === 1 ? variable.defs[0] : null;
  if (!def || seen.has(variable)) return false;
  if (path[0] === ANYWHERE) {
    const fn = localFunction(node, context);
    if (fn) return freshResult(fn, path, () => true, state);
    if (def.type === "ClassName" || def.type === "TSEnumName") return true;
  }
  if (!scope || !contains(scope, def.name)) return false;
  if (variable.references.some((reference) => reference.isWrite() && !reference.init)) return false;
  const inside = { ...state, seen: new Set(seen).add(variable) };
  if (!freshWrites(variable, path, inside)) return false;
  if (def.type !== "Parameter" && def.type !== "Variable") return false;
  if (!freshDefaults(def, path, inside)) return false;
  return def.type === "Parameter"
    ? Boolean(given.get(def.node)?.())
    : freshVariable(def, path, inside);
}

// Is the object at `path` inside `node` made by the function in `state`? Not proven after
// MAX_STEPS, so values that refer to each other many times stay quick to read.
function isFresh(node, path, state) {
  const value = unwrapExpression(node);
  state.steps.left -= 1;
  if (!value || state.steps.left < 0) return false;
  if (PRIMITIVES.has(value.type)) return true;
  const again = (next, rest = path) => isFresh(next, rest, state);
  switch (value.type) {
    case "ArrowFunctionExpression":
    case "FunctionExpression":
      return path[0] !== ANYWHERE || freshResult(value, path, () => true, state);
    case "ClassExpression":
      return true;
    case "AwaitExpression":
    case "SpreadElement":
      return again(value.argument);
    case "AssignmentExpression":
      return value.operator === "=" && again(value.right);
    case "ConditionalExpression":
      return again(value.consequent) && again(value.alternate);
    case "LogicalExpression":
      return again(value.left) && again(value.right);
    case "MemberExpression":
      return again(value.object, [memberKey(value), ...path]);
    case "ArrayExpression":
      return freshArray(value, path, state);
    case "ObjectExpression":
      return freshObject(value, path, state);
    case "NewExpression":
      return freshInstance(value, path, state);
    case "CallExpression":
      return freshCall(value, path, state);
    case "Identifier":
      return freshIdentifier(value, path, state);
    default:
      return false;
  }
}

// `scope` is the function whose own objects count as new. Only a hook gets new arguments.
function freshState(context, scope, isHook) {
  return {
    context,
    given: new Map(isHook ? [[scope, () => true]] : []),
    isFresh,
    scope,
    seen: new Set(),
    steps: { left: MAX_STEPS },
  };
}

module.exports = { freshState, isFresh };
