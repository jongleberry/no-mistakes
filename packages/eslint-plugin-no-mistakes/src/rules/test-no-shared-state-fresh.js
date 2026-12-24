"use strict";

const { isFunction, unwrapExpression } = require("./async-ast");
const { localFunction } = require("./async-consumer-local-proof");
const { resolveVariable, stableConstInitializer } = require("./async-target-bindings");
const { memberPropertyName } = require("./logical-call");
const { rootIdentifier } = require("./import-member");

const PRIMITIVES = new Set(["BinaryExpression", "Literal", "TemplateLiteral", "UnaryExpression"]);
const DEEP_COPIES = new Set(["cloneDeep", "structuredClone"]);

function isRequire(node) {
  const call = unwrapExpression(node);
  return call?.type === "CallExpression" && call.callee.name === "require";
}

// How a name reaches this file: "global", a "module" namespace, an "import" or `require`, or null
// when this file declares it.
function originOf(id, context) {
  const defs = resolveVariable(id, context)?.defs ?? [];
  if (defs.length === 0) return "global";
  const [{ node, type }] = defs;
  if (type === "ImportBinding")
    return node.type === "ImportNamespaceSpecifier" ? "module" : "import";
  // `module.exports` can be any object, such as a store or an array.
  return type === "Variable" && isRequire(node.init) ? "import" : null;
}

// `makeUser` from an import or `require`, or `factories.makeUser` on `import * as factories`. A
// method of an imported or `require`d object, such as `users.find` or `store.getState`, is not an
// imported function.
function isImported(callee, context) {
  if (callee.type === "Identifier") return ["import", "module"].includes(originOf(callee, context));
  const object = callee.type === "MemberExpression" ? unwrapExpression(callee.object) : null;
  return object?.type === "Identifier" && originOf(object, context) === "module";
}

function isDeepCopy(callee, context) {
  const name = callee.type === "MemberExpression" ? memberPropertyName(callee) : callee.name;
  const root = rootIdentifier(callee);
  return DEEP_COPIES.has(name) && Boolean(root) && originOf(root, context) !== null;
}

// Tells whether a value, with everything in it, is made on the spot and visible in this file.
// Everything it does not know is not new. An imported function counts as a factory when all its
// arguments are new.
function createFreshness(context) {
  const functions = new Map();

  // Does the function do nothing but return a new value?
  function returnsNew(fn) {
    if (functions.has(fn)) return functions.get(fn);
    functions.set(fn, false);
    const { body } = fn;
    const [statement, ...rest] = body.type === "BlockStatement" ? body.body : [];
    const isEmpty = body.type === "BlockStatement" && !statement;
    const value = statement?.type === "ReturnStatement" ? statement.argument : null;
    const returned = body.type === "BlockStatement" ? value : body;
    const result =
      !fn.generator && rest.length === 0 && (isEmpty || Boolean(returned && isNew(returned)));
    functions.set(fn, result);
    return result;
  }

  function isNewCall({ arguments: args, callee: called }) {
    const callee = unwrapExpression(called);
    const fn = isFunction(callee) ? callee : localFunction(callee, context);
    if (fn) return returnsNew(fn);
    return isDeepCopy(callee, context) || (isImported(callee, context) && args.every(isNew));
  }

  function isNewInstance({ arguments: args, callee: called }) {
    const callee = unwrapExpression(called);
    const isGlobal = callee.type === "Identifier" && originOf(callee, context) === "global";
    return (isGlobal || isImported(callee, context)) && args.every(isNew);
  }

  function isNew(node) {
    const value = unwrapExpression(node);
    if (PRIMITIVES.has(value.type)) return true;
    switch (value.type) {
      case "ArrowFunctionExpression":
      case "FunctionExpression":
        return returnsNew(value);
      case "AwaitExpression":
      case "SpreadElement":
        return isNew(value.argument);
      case "ConditionalExpression":
        return isNew(value.consequent) && isNew(value.alternate);
      case "LogicalExpression":
        return isNew(value.left) && isNew(value.right);
      case "ArrayExpression":
        return value.elements.every((element) => !element || isNew(element));
      case "ObjectExpression":
        // What a getter returns is unknown.
        return value.properties.every((property) =>
          property.type === "SpreadElement"
            ? isNew(property)
            : property.kind === "init" && isNew(property.value),
        );
      case "CallExpression":
        return isNewCall(value);
      case "NewExpression":
        return isNewInstance(value);
      case "Identifier":
        return (
          (value.name === "undefined" && originOf(value, context) === "global") ||
          PRIMITIVES.has(unwrapExpression(stableConstInitializer(value, context, new Set()))?.type)
        );
      default:
        return false;
    }
  }

  return isNew;
}

module.exports = { createFreshness };
