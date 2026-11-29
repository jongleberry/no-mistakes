"use strict";

const { unwrapExpression } = require("./async-ast");
const { memberPropertyName } = require("./async-target-bindings");

const MKDTEMP_METHODS = new Set([
  "fs.mkdtempSync",
  "fs.mkdtempDisposableSync",
  "fs.promises.mkdtemp",
  "fs.promises.mkdtempDisposable",
  "fs/promises.mkdtemp",
  "fs/promises.mkdtempDisposable",
]);

function isTempAnchor(node, resolve) {
  const expr = unwrapExpression(node);
  if (expr?.type === "AwaitExpression") return isTempAnchor(expr.argument, resolve);
  if (expr?.type === "MemberExpression" && memberPropertyName(expr) === "path") {
    return isTempAnchor(expr.object, resolve);
  }
  if (expr?.type !== "CallExpression") return false;
  const binding = resolve(expr.callee);
  return binding === "os.tmpdir" || MKDTEMP_METHODS.has(binding);
}

module.exports = { isTempAnchor };
