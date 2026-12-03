"use strict";

const { isFunction, traverse, unwrapExpression, unwrapSequence } = require("./async-ast");
const { resolveVariable } = require("./async-target-bindings");
const { resolveModuleBinding } = require("./module-binding");
const { memberOrigin, readsExternalDefault } = require("./openai-chat-object");
const { hasLaterWrite, localCallable, singleInit } = require("./openai-chat-writes");
const path = require("./openai-chat-path");

const { MAX_DEPTH, SDK, OTHER, UNKNOWN, sdk, other, unknown, combineTraces } = path;
const { importOrigin, leaf, memoized, moduleOrigin, pathOf, step } = path;

const CONCRETE_OTHER = new Set([
  "Literal",
  "TemplateLiteral",
  "ObjectExpression",
  "ArrayExpression",
  "JSXElement",
  "JSXFragment",
  "BinaryExpression",
  "UnaryExpression",
  "UpdateExpression",
]);

function returnValues(context, fn) {
  const values = [];
  traverse(
    context,
    fn.body,
    (child) => {
      if (child.type === "ReturnStatement") values.push(child.argument || null);
    },
    fn,
  );
  return values;
}

function classifyClass(classNode, context, modules, seen, depth) {
  if (!classNode || depth > MAX_DEPTH) return leaf(unknown(), false, Boolean(classNode));
  if (seen.has(classNode)) return leaf(unknown(), true);
  return memoized(modules, classNode, depth, MAX_DEPTH, () => {
    const hasReturn = classNode.body?.body?.some(
      (m) => m.kind === "constructor" && m.value?.body && returnValues(context, m.value).length > 0,
    );
    if (hasReturn) return leaf(unknown());
    if (!classNode.superClass) return leaf(other());
    const next = new Set(seen).add(classNode);
    const superLocal = localCallable(classNode.superClass, context);
    if (superLocal?.kind === "class") {
      return step(classifyClass(superLocal.node, context, modules, next, depth + 1));
    }
    const superRes = step(trace(classNode.superClass, context, modules, next, depth + 1));
    const status = superRes.origin.status;
    const origin =
      status === SDK
        ? sdk()
        : status === OTHER && isExternalBinding(classNode.superClass, context)
          ? other()
          : unknown();
    return { ...superRes, origin };
  });
}

function functionResult(fn, context, modules, seen, depth) {
  if (!fn.body || depth > MAX_DEPTH) return leaf(unknown(), false, depth > MAX_DEPTH);
  if (seen.has(fn)) return leaf(unknown(), true);
  return memoized(modules, fn, depth, MAX_DEPTH, () => {
    const next = new Set(seen).add(fn);
    if (fn.body.type !== "BlockStatement")
      return step(trace(fn.body, context, modules, next, depth + 1));
    let acc = null;
    for (const value of returnValues(context, fn)) {
      const res = value ? step(trace(value, context, modules, next, depth + 1)) : leaf(other());
      acc = acc ? combineTraces(acc, res) : res;
      if (acc.origin.status === UNKNOWN && !acc.cyclic && !acc.hitDepth) break;
    }
    return acc ?? leaf(other());
  });
}

function isExternalBinding(node, context, depth = 0) {
  node = unwrapSequence(unwrapExpression(node));
  if (!node || depth > MAX_DEPTH) return false;
  if (node.type === "AwaitExpression") return isExternalBinding(node.argument, context, depth + 1);
  const budget = { remaining: MAX_DEPTH - depth };
  if (node.type === "ImportExpression" || resolveModuleBinding(node, context, new Set(), budget))
    return true;
  if (node.type === "MemberExpression") return isExternalBinding(node.object, context, depth + 1);
  if (node.type === "CallExpression") return isExternalBinding(node.callee, context, depth + 1);
  if (node.type !== "Identifier") return false;
  return isExternalBinding(singleInit(node, context), context, depth + 1);
}

function classifyNew(callee, context, modules, seen, depth) {
  callee = unwrapSequence(unwrapExpression(callee));
  if (!callee || depth > MAX_DEPTH) return leaf(unknown(), false, Boolean(callee));
  const local = localCallable(callee, context);
  if (local?.kind === "class")
    return step(classifyClass(local.node, context, modules, seen, depth + 1));
  if (local?.kind === "function") return leaf(unknown());
  const res = step(trace(callee, context, modules, seen, depth + 1));
  if (res.origin.status === SDK) return { ...res, origin: sdk() };
  const root = callee.type === "MemberExpression" ? pathOf(callee, context, false).root : callee;
  const isOther = res.origin.status === OTHER && isExternalBinding(root, context);
  return { ...res, origin: isOther ? other() : unknown() };
}

function classifyCall(node, context, modules, seen, depth) {
  const binding = resolveModuleBinding(node, context);
  if (binding) return leaf(moduleOrigin(binding, modules));
  const callee = unwrapSequence(unwrapExpression(node.callee));
  if (node.type === "NewExpression") return classifyNew(callee, context, modules, seen, depth);
  const local = localCallable(callee, context);
  if (local?.kind === "function")
    return step(functionResult(local.node, context, modules, seen, depth + 1));
  if (local?.kind === "class") return leaf(unknown());
  const res = step(trace(callee, context, modules, seen, depth + 1));
  if (res.origin.status === OTHER && isExternalBinding(callee, context, depth + 1)) return res;
  return {
    ...res,
    origin: res.origin.status === SDK && res.origin.segments.length === 0 ? sdk() : unknown(),
  };
}

function classifyIdentifier(node, context, modules, seen, depth) {
  const variable = resolveVariable(node, context);
  if (
    node.name === "undefined" &&
    !variable?.defs.some((def) => def.type && def.type !== "ImplicitGlobalVariable")
  ) {
    return leaf(other());
  }
  if (variable && seen.has(variable)) return leaf(unknown(), true);
  if (!variable || variable.defs.length !== 1) return leaf(unknown());
  const def = variable.defs[0];
  if (def.type === "ClassName") return leaf(unknown());
  if (def.type === "FunctionName") return leaf(hasLaterWrite(node, context) ? unknown() : other());
  const budget = { remaining: MAX_DEPTH - depth };
  const fact = resolveModuleBinding(node, context, new Set(), budget);
  if (fact) {
    const origin = moduleOrigin(fact, modules);
    const fallback = origin.status === OTHER ? path.moduleDefault(def) : null;
    if (fallback) {
      const result = trace(fallback, context, modules, new Set(seen).add(variable), depth + 1);
      if (result.origin.status !== OTHER) return step({ ...result, origin: unknown() });
    }
    return { ...leaf(origin), hops: MAX_DEPTH - depth - budget.remaining - 1 };
  }
  if (!budget.hitDepth && readsExternalDefault(node, def, context, modules)) return leaf(other());
  const init = singleInit(node, context, variable);
  if (!init) return leaf(unknown(), false, budget.hitDepth);
  return memoized(modules, variable, depth, MAX_DEPTH, () =>
    step(trace(init, context, modules, new Set(seen).add(variable), depth + 1)),
  );
}

function memberTrace(node, context, modules, seen, depth) {
  let hitCycle = false;
  let hitDepth = false;
  let hops = 0;
  const probe = (child, ctx, mods, childSeen, childDepth = depth + 1) => {
    const res = trace(child, ctx, mods, childSeen, childDepth);
    if (res.cyclic) hitCycle = true;
    if (res.hitDepth || childDepth > MAX_DEPTH) hitDepth = true;
    hops = Math.max(hops, childDepth - depth + res.hops);
    return res.origin;
  };
  const origin = memberOrigin(node, context, modules, seen, probe, depth);
  if (origin.hitDepth) hitDepth = true;
  return {
    origin: { status: origin.status, segments: origin.segments },
    hops,
    cyclic: hitCycle,
    hitDepth,
  };
}

function trace(node, context, modules, seen = new Set(), depth = 0) {
  node = unwrapSequence(unwrapExpression(node));
  if (!node || depth > MAX_DEPTH) return leaf(unknown(), false, Boolean(node));
  if (node.type === "NewExpression" || node.type === "CallExpression") {
    return classifyCall(node, context, modules, seen, depth);
  }
  if (node.type === "AwaitExpression")
    return step(trace(node.argument, context, modules, seen, depth + 1));
  if (node.type === "YieldExpression") return leaf(unknown());
  if (node.type === "AssignmentExpression") {
    const right = step(trace(node.right, context, modules, seen, depth + 1));
    const logical = node.operator === "||=" || node.operator === "&&=" || node.operator === "??=";
    return logical
      ? combineTraces(step(trace(node.left, context, modules, seen, depth + 1)), right)
      : right;
  }
  if (node.type === "ConditionalExpression" || node.type === "LogicalExpression") {
    const left = node.type === "ConditionalExpression" ? node.consequent : node.left;
    const right = node.type === "ConditionalExpression" ? node.alternate : node.right;
    return combineTraces(
      step(trace(left, context, modules, seen, depth + 1)),
      step(trace(right, context, modules, seen, depth + 1)),
    );
  }
  if (node.type === "ImportExpression") return leaf(importOrigin(node, modules));
  if (node.type === "MemberExpression") return memberTrace(node, context, modules, seen, depth);
  if (CONCRETE_OTHER.has(node.type) || isFunction(node)) return leaf(other());
  if (node.type === "Identifier") return classifyIdentifier(node, context, modules, seen, depth);
  return leaf(unknown());
}

function classify(node, context, modules, seen = new Set(), depth = 0) {
  return trace(node, context, modules, seen, depth).origin;
}

module.exports = { OTHER, SDK, UNKNOWN, classify, isExternalBinding, pathOf };
