"use strict";

const { findContainingFunction } = require("./async-ast");
const { callbackCall, isTestCall, setupCallbackKind } = require("./test-no-shared-state-helpers");

// What registers a function: a hook that runs "before" or "after" every test, another "hook",
// a "suite" or a "test". `named` lists the callbacks that are passed by name.
function createRoles({ context, isSuite, named, namespaces, testAliases, testCalleeNames }) {
  function roleOfCall(call) {
    if (testAliases.isShadowed(call.callee)) return null;
    const kind = setupCallbackKind(call, testCalleeNames, namespaces);
    if (kind && kind !== "per-test") return "hook";
    if (kind) return /\bafter/.test(context.sourceCode.getText(call.callee)) ? "after" : "before";
    if (isSuite(call)) return "suite";
    return isTestCall(call, testCalleeNames, namespaces, context) ? "test" : null;
  }

  function registrations(fn) {
    const calls = named.filter((item) => item.declaration === fn).map((item) => item.call);
    return [...calls, callbackCall(fn)]
      .filter(Boolean)
      .map((call) => ({ call, role: roleOfCall(call) }));
  }

  // The test whose callback holds this node, or null when a hook, a suite or nothing known does.
  function testAround(node) {
    for (let fn = findContainingFunction(node); fn; fn = findContainingFunction(fn)) {
      const roles = registrations(fn).flatMap(({ role }) => role ?? []);
      if (roles.length > 0) return roles.every((role) => role === "test") ? fn : null;
    }
    return null;
  }

  return { registrations, roleOfCall, testAround };
}

module.exports = { createRoles };
