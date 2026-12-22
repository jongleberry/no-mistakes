"use strict";

const { isTransparentExpression, unwrapExpression } = require("./async-ast");
const { matchesRuntimeImport } = require("./configured-runtime-import");
const { logicalCall } = require("./module-mock-helpers");

const REACT_CACHE = { source: "react", imported: "cache" };

function isReactCacheWrapperCall(call, argument, context) {
  if (!context || call?.type !== "CallExpression") return false;
  const target = logicalCall(call);
  const firstArg = target?.arguments?.[0];
  return (
    firstArg &&
    firstArg.type !== "SpreadElement" &&
    unwrapExpression(firstArg) === unwrapExpression(argument) &&
    matchesRuntimeImport(target.callee, REACT_CACHE, context)
  );
}

function reactCacheCallParent(current, parent, context) {
  const call =
    parent?.type === "ArrayExpression" && parent.parent?.type === "CallExpression"
      ? parent.parent
      : parent;
  return isReactCacheWrapperCall(call, current, context) ? call : null;
}

function enclosingExportContainer(node, context) {
  let current = node;
  let parent = current?.parent;
  for (;;) {
    while (isTransparentExpression(parent)) {
      current = parent;
      parent = parent.parent;
    }
    const cacheCall = reactCacheCallParent(current, parent, context);
    if (cacheCall) {
      current = cacheCall;
      parent = cacheCall.parent;
      continue;
    }
    return parent;
  }
}

module.exports = { enclosingExportContainer };
