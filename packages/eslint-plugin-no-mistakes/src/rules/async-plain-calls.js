"use strict";

const { unwrapExpression } = require("./async-ast");
const { memberPropertyName, resolveVariable } = require("./async-target-bindings");
const { importFact } = require("./import-resolution");

const PLAIN_FUNCTIONS = new Set(["Boolean", "Number", "String"]);
const PLAIN_METHODS = {
  JSON: new Set(["parse", "stringify"]),
  Response: new Set(["error", "json", "redirect"]),
};
const NEXT_RESPONSE_METHODS = new Set(["error", "json", "next", "redirect", "rewrite"]);

// Built-in calls, and `NextResponse` from `next/server`, that return a value and never a promise.
function returnsPlainValue(call, context) {
  const callee = unwrapExpression(call.callee);
  const object = callee.type === "MemberExpression" ? unwrapExpression(callee.object) : callee;
  if (object.type !== "Identifier") return false;
  const isGlobal = !resolveVariable(object, context)?.defs.length;
  if (object === callee) return isGlobal && PLAIN_FUNCTIONS.has(callee.name);
  const method = memberPropertyName(callee);
  // `JSON.parse` returns what its reviver returns.
  if (method === "parse" && call.arguments.length !== 1) return false;
  if (isGlobal)
    return Object.hasOwn(PLAIN_METHODS, object.name) && PLAIN_METHODS[object.name].has(method);
  const fact = importFact(object, context);
  return (
    fact?.module === "next/server" &&
    fact.imported === "NextResponse" &&
    NEXT_RESPONSE_METHODS.has(method)
  );
}

module.exports = { returnsPlainValue };
