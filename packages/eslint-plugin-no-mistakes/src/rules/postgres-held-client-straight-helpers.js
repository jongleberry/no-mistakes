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

function collectLocalFunctions(ast) {
  const fns = new Map();
  for (const raw of ast.body ?? []) {
    const stmt = raw.type === "ExportNamedDeclaration" ? raw.declaration : raw;
    if (!stmt) continue;
    if (stmt.type === "FunctionDeclaration" && stmt.id?.name) {
      fns.set(stmt.id.name, stmt);
    } else if (stmt.type === "VariableDeclaration") {
      for (const decl of stmt.declarations ?? []) {
        const init = unwrap(decl.init);
        if (
          decl.id?.type === "Identifier" &&
          (init?.type === "ArrowFunctionExpression" || init?.type === "FunctionExpression")
        ) {
          fns.set(decl.id.name, init);
        }
      }
    }
  }
  return fns;
}

function collectLocalExternalFns(ast, ctx) {
  const fns = collectLocalFunctions(ast);
  const direct = new Set();
  const edges = new Map();
  for (const [name, fn] of fns) {
    const calls = new Set();
    edges.set(name, calls);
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
        if (awaited && externalCall(current, callee, ctx)) direct.add(name);
        const target = identName(callee);
        if (awaited && target && fns.has(target)) calls.add(target);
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
    visit(fn.body, false);
  }
  let changed = true;
  while (changed) {
    changed = false;
    for (const [name, targets] of edges) {
      if (direct.has(name)) continue;
      for (const target of targets) {
        if (direct.has(target)) {
          direct.add(name);
          changed = true;
          break;
        }
      }
    }
  }
  return direct;
}

module.exports = { collectLocalExternalFns, externalCall };
