"use strict";

const { localBodySafe } = require("./async-consumer-local-proof");
const { resolveVariable } = require("./async-target-bindings");
const { createHelperCalleeResolver } = require("./playwright-browser-helper-resolve");

const MAX_HELPER_DEPTH = 32;
const MAX_HELPER_STEPS = 128;
const CALL_WRAPPERS = new Set(["call", "apply", "bind"]);
const PURE_UNARY = new Set(["!", "typeof", "void"]);
const PURE_BINARY = new Set(["===", "!==", "==", "!=", "instanceof"]);
const TEST_PARENTS = new Set([
  "IfStatement",
  "WhileStatement",
  "DoWhileStatement",
  "ForStatement",
  "ConditionalExpression",
]);

function hasLaterWrite(variable) {
  return variable.defs.length > 1 || variable.references.some((ref) => ref.isWrite() && !ref.init);
}

function isPureCheck(expr, parent) {
  return (
    parent.type === "TSTypeQuery" ||
    (parent.type === "UnaryExpression" && PURE_UNARY.has(parent.operator)) ||
    (parent.type === "BinaryExpression" && PURE_BINARY.has(parent.operator)) ||
    (TEST_PARENTS.has(parent.type) && parent.test === expr) ||
    (parent.type === "LogicalExpression" &&
      parent.left === expr &&
      (parent.operator === "&&" || parent.operator === "||") &&
      (parent.parent.type === "ExpressionStatement" || isPureCheck(parent, parent.parent)))
  );
}

function isBoundReceiverArg(expr, parent, bindings, context) {
  if (
    parent.type !== "CallExpression" ||
    parent.arguments[0] !== expr ||
    parent.callee.type !== "MemberExpression" ||
    !CALL_WRAPPERS.has(bindings.memberKey(parent.callee)) ||
    parent.callee.object.type !== "MemberExpression"
  ) {
    return false;
  }
  const receiver = parent.callee.object.object;
  return (
    expr.type === "Identifier" &&
    receiver.type === "Identifier" &&
    resolveVariable(expr, context) === resolveVariable(receiver, context)
  );
}

function attachChain(verdict, name, bounded) {
  return {
    ...verdict,
    ...(verdict.kind === "clean" ? {} : { chain: [name, ...verdict.chain] }),
    bounded,
  };
}

function dispatchBrowserCallArg(expr, parent, helperHooks, reportUnanalyzable) {
  if (!helperHooks || parent.type !== "CallExpression" || parent.callee === expr) return false;
  const argIndex = parent.arguments.indexOf(expr);
  if (argIndex < 0 || parent.arguments.slice(0, argIndex).some((a) => a.type === "SpreadElement")) {
    return false;
  }
  const verdict = helperHooks.followCall(parent, argIndex);
  if (!verdict) return false;
  if (verdict.bounded) helperHooks.onBounded?.();
  if (verdict.kind === "newPage") helperHooks.onHelperNewPage(parent, verdict.chain);
  else if (verdict.kind === "unanalyzable") {
    reportUnanalyzable(parent, verdict.reason, verdict.chain);
  }
  return true;
}

function createBrowserHelperResolver(rootContext, sourceFacts, inspectParamBody) {
  const resolveCalleeTarget = createHelperCalleeResolver(rootContext, sourceFacts);
  const verdicts = new WeakMap();

  function evaluate(
    call,
    argIndex,
    ownerContext,
    active = new Map(),
    depth = 0,
    budget = { remaining: MAX_HELPER_STEPS },
  ) {
    const target = resolveCalleeTarget(call.callee, ownerContext);
    if (!target) return null;
    const { fn, context: helperContext, displayName } = target;
    const offset = fn.params[0]?.type === "Identifier" && fn.params[0].name === "this" ? 1 : 0;
    const slot = offset + argIndex;
    if (active.get(fn)?.has(slot)) return { kind: "clean", bounded: true };
    const cached = verdicts.get(fn)?.get(slot);
    if (cached) return attachChain(cached, displayName, false);
    if (depth >= MAX_HELPER_DEPTH) {
      return {
        kind: "unanalyzable",
        reason: "helper call chain exceeding analysis depth",
        chain: [displayName],
        bounded: true,
      };
    }
    if (budget.remaining-- <= 0) {
      return {
        kind: "unanalyzable",
        reason: "helper call chain exceeding analysis budget",
        chain: [displayName],
        bounded: true,
      };
    }
    let slots = active.get(fn);
    if (!slots) {
      slots = new Set();
      active.set(fn, slots);
    }
    slots.add(slot);
    try {
      let result;
      if (fn.params.slice(0, slot + 1).some((param) => param.type === "RestElement")) {
        result = { kind: "unanalyzable", reason: "rest parameter", chain: [], bounded: false };
      } else if (!localBodySafe(fn, helperContext)) {
        result = {
          kind: "unanalyzable",
          reason: "dynamic `arguments` or `eval`",
          chain: [],
          bounded: false,
        };
      } else if (!fn.params[slot]) {
        result = { kind: "clean", bounded: false };
      } else {
        result = inspectParamBody(fn.params[slot], helperContext, (innerCall, innerArgIndex) =>
          evaluate(innerCall, innerArgIndex, helperContext, active, depth + 1, budget),
        );
      }
      if (!result.bounded || result.kind === "newPage") {
        let fnCache = verdicts.get(fn);
        if (!fnCache) {
          fnCache = new Map();
          verdicts.set(fn, fnCache);
        }
        fnCache.set(slot, {
          kind: result.kind,
          ...(result.reason ? { reason: result.reason } : {}),
          ...(result.chain ? { chain: result.chain } : {}),
        });
      }
      return attachChain(result, displayName, result.bounded);
    } finally {
      slots.delete(slot);
    }
  }

  return { evaluate };
}

module.exports = {
  CALL_WRAPPERS,
  createBrowserHelperResolver,
  dispatchBrowserCallArg,
  hasLaterWrite,
  isBoundReceiverArg,
  isPureCheck,
};
