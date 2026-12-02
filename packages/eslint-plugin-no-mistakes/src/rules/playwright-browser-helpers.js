"use strict";

const { isFunction, unwrapExpression } = require("./async-ast");
const { localBodySafe } = require("./async-consumer-local-proof");
const { resolveVariable, staticImportSource } = require("./async-target-bindings");
const { literalString } = require("./module-mock-helpers");

const MAX_HELPER_DEPTH = 32;
const MAX_HELPER_STEPS = 128;
const CALL_WRAPPERS = new Set(["call", "apply", "bind"]);
const IMPORTED_CALLEE_DEFS = new Set([
  "ImportSpecifier",
  "ImportDefaultSpecifier",
  "TSImportEqualsDeclaration",
]);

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

function stableDef(variable) {
  const defs = variable?.defs.filter((def) => def.node?.type !== "TSDeclareFunction");
  return defs?.length === 1 && !variable.references.some((ref) => ref.isWrite() && !ref.init)
    ? defs[0]
    : null;
}

function isImportedNamespace(node, context, seen) {
  node = unwrapExpression(node);
  const variable = node?.type === "Identifier" ? resolveVariable(node, context) : null;
  const def = variable && !seen.has(variable) ? stableDef(variable) : null;
  if (!def) return false;
  if (def.type === "ImportBinding" && def.node.type === "ImportNamespaceSpecifier") {
    return Boolean(staticImportSource(def));
  }
  return (
    def.type === "Variable" &&
    def.parent?.kind === "const" &&
    def.node.id.type === "Identifier" &&
    Boolean(def.node.init) &&
    isImportedNamespace(def.node.init, context, new Set(seen).add(variable))
  );
}

function resolveCalleeTarget(node, context, bindings, seen = new Set()) {
  node = unwrapExpression(node);
  if (isFunction(node)) {
    return { kind: "fn", fn: node, displayName: node.id?.name || "<anonymous>" };
  }
  if (node?.type === "MemberExpression") {
    const key =
      !node.computed && node.property.type === "Identifier"
        ? node.property.name
        : literalString(node.property);
    return key !== null && isImportedNamespace(node.object, context, seen)
      ? { kind: "imported" }
      : null;
  }
  if (node?.type !== "Identifier") return null;
  const variable = resolveVariable(node, context);
  const def = variable && !seen.has(variable) ? stableDef(variable) : null;
  if (!def) return null;
  const nextSeen = new Set(seen).add(variable);
  if (def.type === "FunctionName" && def.node.type === "FunctionDeclaration") {
    return { kind: "fn", fn: def.node, displayName: node.name };
  }
  if (def.type === "ImportBinding") {
    return staticImportSource(def) && IMPORTED_CALLEE_DEFS.has(def.node.type)
      ? { kind: "imported" }
      : null;
  }
  if (def.type !== "Variable" || def.parent?.kind !== "const" || !def.node.init) return null;
  if (def.node.id.type === "Identifier") {
    const inner = resolveCalleeTarget(def.node.init, context, bindings, nextSeen);
    return inner?.kind === "fn" ? { ...inner, displayName: node.name } : inner;
  }
  if (
    def.node.id.type === "ObjectPattern" &&
    isImportedNamespace(def.node.init, context, nextSeen) &&
    def.node.id.properties.some((prop) => {
      if (prop.type !== "Property" || bindings.propertyKey(prop) === null) return false;
      const target = prop.value.type === "AssignmentPattern" ? prop.value.left : prop.value;
      return target.type === "Identifier" && target.name === node.name;
    })
  ) {
    return { kind: "imported" };
  }
  return null;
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

function createBrowserHelperResolver(context, bindings, inspectParamBody) {
  const verdicts = new WeakMap();

  function evaluate(
    call,
    argIndex,
    active = new Map(),
    depth = 0,
    budget = { remaining: MAX_HELPER_STEPS },
  ) {
    const target = resolveCalleeTarget(call.callee, context, bindings);
    if (!target) return null;
    if (target.kind === "imported") return { kind: "clean", bounded: false };
    const { fn, displayName } = target;
    const slot =
      (fn.params[0]?.type === "Identifier" && fn.params[0].name === "this" ? 1 : 0) + argIndex;
    if (active.get(fn)?.has(slot)) return { kind: "clean", bounded: true };
    const cached = verdicts.get(fn)?.get(slot);
    if (cached) return attachChain(cached, displayName, false);
    if (depth >= MAX_HELPER_DEPTH || budget.remaining-- <= 0) {
      const limit = depth >= MAX_HELPER_DEPTH ? "depth" : "budget";
      return {
        kind: "unanalyzable",
        reason: `helper call chain exceeding analysis ${limit}`,
        chain: [displayName],
        bounded: true,
      };
    }
    const slots = active.get(fn) || new Set();
    active.set(fn, slots);
    slots.add(slot);
    try {
      let result;
      if (fn.params.slice(0, slot + 1).some((param) => param.type === "RestElement")) {
        result = { kind: "unanalyzable", reason: "rest parameter", chain: [], bounded: false };
      } else if (!localBodySafe(fn, context)) {
        result = {
          kind: "unanalyzable",
          reason: "dynamic `arguments` or `eval`",
          chain: [],
          bounded: false,
        };
      } else if (!fn.params[slot]) {
        result = { kind: "clean", bounded: false };
      } else {
        result = inspectParamBody(fn.params[slot], (innerCall, innerArgIndex) =>
          evaluate(innerCall, innerArgIndex, active, depth + 1, budget),
        );
      }
      if (!result.bounded || result.kind === "newPage") {
        const fnCache = verdicts.get(fn) || new Map();
        verdicts.set(fn, fnCache);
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
  isBoundReceiverArg,
};
