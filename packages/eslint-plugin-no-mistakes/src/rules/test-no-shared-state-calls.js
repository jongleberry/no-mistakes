"use strict";

const { isFunction, returnValues, unwrapExpression } = require("./async-ast");
const { localFunction } = require("./async-consumer-local-proof");
const { resolveVariable } = require("./async-target-bindings");
const { rootIdentifier } = require("./import-member");
const { memberKey } = require("./test-no-shared-state-helpers");
const { ANYWHERE, below, contains, enterFunction } = require("./test-no-shared-state-paths");

const words = (text) => new Set(text.split(" "));

// These return a new list that still holds the elements of the old one.
const COPIES = words(
  "concat entries filter flat slice toReversed toSorted toSpliced values with map flatMap",
);
// These return something the receiver holds. So does `getState()`, but not `screen.getByRole()`.
const LOOKUPS = words("at find findLast get next pop shift");
const GETTER = /^get(?!By|AllBy|Element)[A-Z]/;
const RETURNS_RECEIVER = words("add copyWithin fill reverse set sort");
const RETURNS_ARGUMENT = words(
  "assign defineProperties defineProperty extend freeze merge mocked preventExtensions reactive seal setPrototypeOf",
);
const RETURNS_MODULE = words("importActual importMock require requireActual requireMock");
const DEEP_COPIES = words("cloneDeep deepClone deepCopy klona structuredClone");
// These move the values of their argument to other keys.
const MOVES_KEYS = words("entries fromEntries groupBy of values");

function functionValue(node, context) {
  const value = unwrapExpression(node);
  return isFunction(value) ? value : localFunction(value, context);
}

// Is everything these arguments hold new?
function freshArguments(args, state) {
  return args.every((argument) => state.isFresh(argument, [ANYWHERE], state));
}

// Is what a function of this file returns new at `path`?
function freshResult(fn, path, given, state) {
  if (fn.generator || state.seen.has(fn)) return false;
  const values = fn.body.type === "BlockStatement" ? returnValues(state.context, fn) : [fn.body];
  const inside = { ...enterFunction(fn, given, state), seen: new Set(state.seen).add(fn) };
  return values.every((value) => !value || state.isFresh(value, path, inside));
}

function isGlobal(node, context) {
  return node.type === "Identifier" && !resolveVariable(node, context)?.defs.length;
}

function freshGlobalCall(name, method, args, path, state) {
  if (name === "JSON") return true;
  const [first, callback] = args;
  if (name === "Promise") {
    if (method !== "resolve" && method !== "all") return freshArguments(args, state);
    return !first || state.isFresh(first, path, state);
  }
  if (path.length === 0) return !RETURNS_ARGUMENT.has(method) || state.isFresh(first, path, state);
  const made = method === "from" && functionValue(callback, state.context);
  if (made) return freshResult(made, below(path, 1), () => freshArguments([first], state), state);
  return MOVES_KEYS.has(method)
    ? freshArguments(args, state)
    : args.every((argument) => state.isFresh(argument, path, state));
}

// Undefined when the method is not one of the known collection methods.
function freshCollectionCall(object, method, args, path, state) {
  const receiver = (at) => state.isFresh(object, at, state);
  if (LOOKUPS.has(method) || GETTER.test(method)) return receiver([null, ...path]);
  if (RETURNS_RECEIVER.has(method))
    return receiver(path) && (path.length === 0 || freshArguments(args, state));
  if (method === "reduce" || method === "reduceRight")
    return args.length > 1 && path.length === 0
      ? state.isFresh(args[1], path, state)
      : receiver([ANYWHERE]) && freshArguments(args, state);
  if (!COPIES.has(method)) return undefined;
  if (path.length === 0) return true;
  const callback = ["flatMap", "map"].includes(method)
    ? functionValue(args[0], state.context)
    : null;
  if (callback) {
    const at = method === "map" ? below(path, 1) : path;
    return freshResult(callback, at, () => receiver([ANYWHERE]), state);
  }
  const added = ["concat", "toSpliced", "with"].includes(method) ? args : [];
  return receiver(path) && freshArguments(added, state);
}

// Does the call start from something the hook did not make, such as an imported factory?
function startsOutside(object, { context, scope }) {
  const root = rootIdentifier(object);
  const def = root && resolveVariable(root, context)?.defs[0];
  return Boolean(root) && !(def && contains(scope, def.name));
}

// A factory result is new. Below it are the objects the factory was given.
function freshCall(node, path, state) {
  const callee = unwrapExpression(node.callee);
  const args = node.arguments;
  const { context } = state;
  const called = functionValue(callee, context);
  if (called) return freshResult(called, path, () => freshArguments(args, state), state);
  const method = callee.type === "MemberExpression" ? memberKey(callee) : callee.name;
  if (DEEP_COPIES.has(method)) return true;
  if (RETURNS_MODULE.has(method)) return false;
  const object = callee.type === "MemberExpression" ? unwrapExpression(callee.object) : null;
  if (
    object &&
    isGlobal(object, context) &&
    ["Array", "JSON", "Object", "Promise"].includes(object.name)
  )
    return freshGlobalCall(object.name, method, args, path, state);
  if (RETURNS_ARGUMENT.has(method) && args.length > 0 && !state.isFresh(args[0], path, state))
    return false;
  const collection = object && freshCollectionCall(object, method ?? "", args, path, state);
  if (typeof collection === "boolean") return collection;
  if (path.length === 0) return true;
  const source = object ?? (callee.type === "CallExpression" ? callee : null);
  return (
    freshArguments(args, state) &&
    (!source || startsOutside(source, state) || state.isFresh(source, [ANYWHERE], state))
  );
}

// `new Proxy(target, ...)` and `new Object(value)` write through to their argument.
function freshInstance(node, path, state) {
  const { name } = unwrapExpression(node.callee);
  if ((name === "Proxy" || name === "Object") && node.arguments.length > 0)
    return state.isFresh(node.arguments[0], path, state);
  return path.length === 0 || freshArguments(node.arguments, state);
}

module.exports = {
  COPIES,
  LOOKUPS,
  freshArguments,
  freshCall,
  freshInstance,
  freshResult,
  functionValue,
};
