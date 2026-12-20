"use strict";

const { staticImportSource } = require("./async-target-bindings");
const { findVariable } = require("./postgres-cursor-ast");
const {
  dropHold,
  holdByName,
  identName,
  propName,
  releaseName,
  unwrap,
} = require("./postgres-held-client-straight-facts");

function scanExpr(node, holds, pools, ctx) {
  let uncertain = false;
  const walk = (value, awaitDepth) => {
    const current = unwrap(value);
    if (!current || uncertain) return;
    if (current.type === "ConditionalExpression" || current.type === "LogicalExpression") {
      uncertain = true;
      return;
    }
    if (current.type === "AwaitExpression") {
      walk(current.argument, awaitDepth + 1);
      return;
    }
    if (current.type === "CallExpression") {
      for (const arg of current.arguments ?? []) walk(arg, awaitDepth);
      const released = releaseName(current);
      if (released) dropHold(holds, released);
      if (!released && !knownCall(current, holds, pools, ctx, awaitDepth)) uncertain = true;
      return;
    }
    if (
      current.type === "FunctionExpression" ||
      current.type === "ArrowFunctionExpression" ||
      current.type === "FunctionDeclaration" ||
      current.type === "ClassDeclaration" ||
      current.type === "ClassExpression"
    ) {
      return;
    }
    for (const key of Object.keys(current)) {
      if (key === "parent" || key === "loc" || key === "range" || key === "typeAnnotation")
        continue;
      const child = current[key];
      if (Array.isArray(child)) child.forEach((item) => walk(item, awaitDepth));
      else if (child && child.type) walk(child, awaitDepth);
    }
  };
  walk(node, 0);
  return uncertain;
}

function knownCall(call, holds, pools, ctx, awaitDepth) {
  const callee = unwrap(call.callee);
  const member = propName(callee);
  const object = identName(callee?.object);
  const heldPool = object && holds.find((hold) => hold.pool === object);
  if ((member === "query" || member === "connect") && pools.has(object)) {
    if (!ctx.external && heldPool)
      ctx.hits.push({ node: call, client: heldPool.name, name: member });
    return true;
  }
  if (member && holdByName(holds, object)) return true;
  const called = identName(callee);
  if (!ctx.external && called && ctx.env.checkoutHelpers.has(called)) {
    const passed = (call.arguments ?? [])
      .map((arg) => identName(arg))
      .find((name) => pools.has(name));
    const held = passed && holds.find((hold) => hold.pool === passed);
    if (held) ctx.hits.push({ node: call, client: held.name, name: called });
    return true;
  }
  if (ctx.external && awaitDepth > 0 && holds.length && externalCall(call, callee, ctx)) {
    ctx.hits.push({ node: call, client: holds[0].name, name: called || member || "call" });
    return true;
  }
  return false;
}

function externalCall(call, callee, ctx) {
  if (call.optional) return false;
  const name = identName(callee);
  if (name && ctx.env.allowReceivers.has(name)) return false;
  if (name === "fetch" && !ctx.imports.has("fetch") && !ctx.locals.has("fetch")) return true;
  if (
    callee?.type === "MemberExpression" &&
    propName(callee) === "fetch" &&
    identName(callee.object) === "globalThis" &&
    !ctx.locals.has("globalThis") &&
    !ctx.imports.has("globalThis")
  ) {
    return true;
  }
  const binding = name && ctx.imports.get(name);
  if (binding && ctx.env.externalModules.has(binding.source)) return true;
  if (callee?.type === "MemberExpression") {
    const object = identName(callee.object);
    if (object && ctx.env.allowReceivers.has(object)) return false;
    return ctx.env.externalModules.has(receiverModule(unwrap(callee.object), ctx.context));
  }
  return false;
}

function receiverModule(receiver, context) {
  const variable = findVariable(context, receiver);
  if (variable?.defs.length !== 1) return null;
  const [definition] = variable.defs;
  if (definition.type === "ImportBinding") return staticImportSource(definition);
  if (definition.type !== "Variable") return null;
  if (variable.references.some((reference) => reference.isWrite() && !reference.init)) return null;
  const init = unwrap(definition.node.init);
  if (init?.type !== "NewExpression") return null;
  const constructor = unwrap(init.callee);
  const imported = findVariable(
    context,
    constructor?.type === "MemberExpression" ? unwrap(constructor.object) : constructor,
  );
  const [binding] = imported?.defs ?? [];
  return staticImportSource(binding);
}

module.exports = { scanExpr };
