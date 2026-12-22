"use strict";

const {
  identName,
  importBinding,
  propName,
  unwrap,
} = require("./postgres-held-client-straight-facts");
const { unboundGlobal } = require("./postgres-held-client-bindings");
const { resolveRuntimeVariable } = require("./async-target-bindings");

const PROMISE_COMBINATORS = new Set(["all", "allSettled", "race", "any"]);
const PROMISE_CHAIN_METHODS = new Set(["then", "catch", "finally"]);

function externalCall(call, callee, ctx) {
  if (call.optional) return false;
  const name = identName(callee);
  if (name && ctx.env.allowReceivers.has(name)) return false;
  if (unboundGlobal(callee, ctx.context, "fetch")) return true;
  if (
    callee?.type === "MemberExpression" &&
    propName(callee) === "fetch" &&
    unboundGlobal(unwrap(callee.object), ctx.context, "globalThis")
  ) {
    return true;
  }
  const binding = importBinding(callee, ctx.imports, ctx.context);
  if (binding && ctx.env.externalModules.has(binding.source)) return true;
  if (callee?.type === "MemberExpression") {
    const object = identName(callee.object);
    if (object && ctx.env.allowReceivers.has(object)) return false;
    return ctx.env.externalModules.has(receiverModule(unwrap(callee.object), ctx));
  }
  return false;
}

function receiverModule(receiver, ctx) {
  if (receiver?.type !== "Identifier") return null;
  const direct = importBinding(receiver, ctx.imports, ctx.context);
  if (direct) return direct.source;
  const variable = resolveRuntimeVariable(receiver, ctx.context);
  if (variable?.defs.length !== 1) return null;
  const [definition] = variable.defs;
  if (definition.type !== "Variable") return null;
  if (variable.references.some((reference) => reference.isWrite() && !reference.init)) return null;
  const init = unwrap(definition.node.init);
  if (init?.type !== "NewExpression") return null;
  const constructor = unwrap(init.callee);
  const target = constructor?.type === "MemberExpression" ? constructor.object : constructor;
  return importBinding(target, ctx.imports, ctx.context)?.source ?? null;
}

function stableLocalBinding(id, context) {
  if (id?.type !== "Identifier") return null;
  const variable = resolveRuntimeVariable(id, context);
  if (!variable) return null;
  if (variable.references.some((reference) => reference.isWrite() && !reference.init)) return null;
  return variable;
}

function collectLocalFunctions(ast, context) {
  const fns = new Map();
  for (const raw of ast.body ?? []) {
    const stmt = raw.type === "ExportNamedDeclaration" ? raw.declaration : raw;
    if (!stmt) continue;
    if (stmt.type === "FunctionDeclaration" && stmt.id?.name) {
      const binding = stableLocalBinding(stmt.id, context);
      if (binding) fns.set(binding, stmt);
    } else if (stmt.type === "VariableDeclaration") {
      for (const decl of stmt.declarations ?? []) {
        const init = unwrap(decl.init);
        if (
          decl.id?.type === "Identifier" &&
          (init?.type === "ArrowFunctionExpression" || init?.type === "FunctionExpression")
        ) {
          const binding = stableLocalBinding(decl.id, context);
          if (binding) fns.set(binding, init);
        }
      }
    }
  }
  return fns;
}

function isPromiseCombinator(callee, context) {
  return (
    callee?.type === "MemberExpression" &&
    !callee.optional &&
    PROMISE_COMBINATORS.has(propName(callee)) &&
    unboundGlobal(unwrap(callee.object), context, "Promise")
  );
}

function visitHelperBody(fn, binding, fns, direct, calls, ctx) {
  const visit = (node, awaited) => {
    const current = unwrap(node);
    if (!current || typeof current !== "object") return;
    if (
      current !== fn &&
      (current.type === "FunctionDeclaration" ||
        current.type === "FunctionExpression" ||
        current.type === "ArrowFunctionExpression")
    ) {
      return;
    }
    if (current.type === "AwaitExpression" || current.type === "ReturnStatement") {
      visit(current.argument, true);
      return;
    }
    if (current.type === "ConditionalExpression") {
      visit(current.test, false);
      visit(current.consequent, awaited);
      visit(current.alternate, awaited);
      return;
    }
    if (current.type === "LogicalExpression") {
      visit(current.left, awaited);
      visit(current.right, awaited);
      return;
    }
    if (current.type === "SequenceExpression") {
      const exprs = current.expressions ?? [];
      for (let i = 0; i < exprs.length; i += 1) visit(exprs[i], i === exprs.length - 1 && awaited);
      return;
    }
    if (current.type === "CallExpression") {
      const callee = unwrap(current.callee);
      if (awaited) {
        if (externalCall(current, callee, ctx)) direct.add(binding);
        if (callee?.type === "Identifier") {
          const target = resolveRuntimeVariable(callee, ctx.context);
          if (target && fns.has(target)) calls.add(target);
        }
        if (isPromiseCombinator(callee, ctx.context)) {
          const first = unwrap(current.arguments?.[0]);
          if (first?.type === "ArrayExpression") {
            for (const el of first.elements ?? []) {
              if (el?.type === "SpreadElement") visit(el.argument, false);
              else visit(el, true);
            }
          } else {
            visit(current.arguments?.[0], false);
          }
          for (let i = 1; i < (current.arguments?.length ?? 0); i += 1) {
            visit(current.arguments[i], false);
          }
          return;
        }
        if (
          callee?.type === "MemberExpression" &&
          !callee.optional &&
          PROMISE_CHAIN_METHODS.has(propName(callee))
        ) {
          visit(callee.object, true);
          for (const arg of current.arguments ?? []) visit(arg, false);
          return;
        }
      }
      visit(current.callee, false);
      for (const arg of current.arguments ?? []) visit(arg, false);
      return;
    }
    for (const key of Object.keys(current)) {
      if (key === "parent" || key === "loc" || key === "range" || key === "typeAnnotation") {
        continue;
      }
      const child = current[key];
      if (Array.isArray(child)) child.forEach((item) => visit(item, false));
      else if (child?.type) visit(child, false);
    }
  };
  visit(fn.body, fn.body?.type !== "BlockStatement");
}

function collectLocalExternalFns(ast, ctx) {
  const fns = collectLocalFunctions(ast, ctx.context);
  const direct = new Set();
  const edges = new Map();
  for (const [binding, fn] of fns) {
    const calls = new Set();
    edges.set(binding, calls);
    visitHelperBody(fn, binding, fns, direct, calls, ctx);
  }
  let changed = true;
  while (changed) {
    changed = false;
    for (const [binding, targets] of edges) {
      if (direct.has(binding)) continue;
      for (const target of targets) {
        if (direct.has(target)) {
          direct.add(binding);
          changed = true;
          break;
        }
      }
    }
  }
  return direct;
}

function isLocalExternalCall(callee, ctx) {
  if (callee?.type !== "Identifier" || !ctx.localExternalFns?.size) return false;
  if (ctx.env.allowReceivers.has(callee.name)) return false;
  const binding = resolveRuntimeVariable(callee, ctx.context);
  return Boolean(binding && ctx.localExternalFns.has(binding));
}

module.exports = { collectLocalExternalFns, externalCall, isLocalExternalCall };
