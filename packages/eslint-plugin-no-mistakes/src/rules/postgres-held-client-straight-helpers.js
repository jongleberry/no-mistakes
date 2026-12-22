"use strict";

const {
  identName,
  importBinding,
  propName,
  unwrap,
} = require("./postgres-held-client-straight-facts");
const { unboundGlobal } = require("./postgres-held-client-bindings");
const { resolveRuntimeVariable } = require("./async-target-bindings");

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

function collectLocalExternalFns(ast, ctx) {
  const fns = collectLocalFunctions(ast, ctx.context);
  const direct = new Set();
  const edges = new Map();
  for (const [binding, fn] of fns) {
    const calls = new Set();
    edges.set(binding, calls);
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
      if (current.type === "AwaitExpression") {
        visit(current.argument, true);
        return;
      }
      if (current.type === "ReturnStatement") {
        visit(current.argument, true);
        return;
      }
      if (current.type === "CallExpression") {
        const callee = unwrap(current.callee);
        if (awaited && externalCall(current, callee, ctx)) direct.add(binding);
        if (awaited && callee?.type === "Identifier") {
          const target = resolveRuntimeVariable(callee, ctx.context);
          if (target && fns.has(target)) calls.add(target);
        }
      }
      for (const key of Object.keys(current)) {
        if (key === "parent" || key === "loc" || key === "range" || key === "typeAnnotation") {
          continue;
        }
        const child = current[key];
        if (Array.isArray(child)) child.forEach((item) => visit(item, awaited));
        else if (child?.type) visit(child, awaited);
      }
    };
    visit(fn.body, fn.body?.type !== "BlockStatement");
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
