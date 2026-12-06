"use strict";

const { isFunction, unwrapExpression } = require("./async-ast");
const { memberPropertyName } = require("./ast-property-name");
const { resolveVariable } = require("./async-target-bindings");
const { isPoolConstructor } = require("./postgres-pool-constructor");
const { NON_CLIENT } = require("./postgres-held-client-join");
const { resolveModuleBinding } = require("./postgres-module-binding");
const {
  adoptPool,
  annotationKind,
  globalFetch,
  importBindingSource,
  isConcrete,
  writtenBesides,
} = require("./postgres-held-client-bindings");
const { calleeName, classifyCall, classifyMember } = require("./postgres-held-client-calls");

function moduleBindingKind(binding, env) {
  if (!binding) return null;
  if (binding.status === "unresolved") return { kind: "unknown", reason: "dynamic-require" };
  if (env.pgModules.has(binding.source)) {
    return binding.name === "Pool"
      ? { kind: "postgres-constructor", name: "Pool" }
      : { kind: "postgres" };
  }
  if (env.externalModules.has(binding.source)) {
    return { kind: "external", module: binding.source, name: binding.name ?? binding.source };
  }
  return { kind: "foreign", module: binding.source, name: binding.name ?? binding.source };
}

function classifyIdentifier(node, context, env, seen) {
  if (globalFetch(node, context)) return { kind: "external", module: null, name: "fetch" };
  const variable = resolveVariable(node, context);
  if (!variable) return { kind: "other" };
  if (env.heldBindings?.has(variable)) {
    const target = env.heldBindings.get(variable);
    if (target && target !== NON_CLIENT && (!env.held || env.held.has(target))) {
      env.usedHeldBindings = true;
      return { kind: "held-client", variable, name: node.name };
    }
  }
  if (variable.defs.length !== 1 || seen.has(variable)) {
    return { kind: "unknown", reason: "reassigned" };
  }
  const definition = variable.defs[0];
  if (definition.type === "ImportBinding") {
    if (definition.parent?.importKind === "type" || definition.node?.importKind === "type") {
      return { kind: "other" };
    }
    const imported = importBindingSource(definition);
    if (!imported) return { kind: "unknown", reason: "dynamic-import" };
    if (env.pgModules.has(imported.module)) {
      return imported.name === "Pool"
        ? { kind: "postgres-constructor", name: "Pool" }
        : { kind: "postgres" };
    }
    if (env.externalModules.has(imported.module)) {
      return { kind: "external", module: imported.module, name: imported.name };
    }
    return { kind: "foreign", module: imported.module, name: imported.name };
  }
  const bindingId =
    definition.name?.type === "Identifier"
      ? definition.name
      : definition.node?.type === "Identifier"
        ? definition.node
        : null;
  if (writtenBesides(variable, node)) return { kind: "unknown", reason: "reassigned" };
  if (definition.type === "Parameter") {
    const paramArg = env.paramExprs?.get(variable);
    if (paramArg) {
      seen.add(variable);
      return classify(paramArg, context, env, seen);
    }
    const annotated = annotationKind(bindingId, context, env);
    if (annotated?.kind === "pool")
      return { kind: "pool", variable, key: variable, name: node.name };
    if (annotated) return { ...annotated, variable };
    return { kind: "unknown", reason: "parameter" };
  }
  if (definition.type === "FunctionName") return { kind: "local-function", fn: definition.node };
  if (definition.type === "Variable") {
    const mod = moduleBindingKind(resolveModuleBinding(node, context), env);
    if (mod) return mod;
  }
  if (definition.type !== "Variable" || definition.node?.id?.type !== "Identifier") {
    return { kind: "unknown", reason: "destructure" };
  }
  seen.add(variable);
  const initKind = definition.node.init ? classify(definition.node.init, context, env, seen) : null;
  const annotated = annotationKind(definition.node.id, context, env);
  if (initKind?.kind === "pool") return adoptPool(initKind, variable, node.name);
  if (annotated?.kind === "pool") return { kind: "pool", variable, key: variable, name: node.name };
  if (annotated && !isConcrete(initKind)) return { ...annotated, variable };
  if (isConcrete(initKind)) return adoptPool(initKind, variable, node.name);
  return initKind ?? annotated ?? { kind: "unknown", reason: "uninitialized" };
}

function classify(node, context, env, seen = new Set()) {
  const expression = unwrapExpression(node);
  if (!expression) return { kind: "unknown", reason: "empty" };
  if (isFunction(expression)) return { kind: "local-function", fn: expression };
  if (expression.type === "AwaitExpression" || expression.type === "YieldExpression") {
    return classify(expression.argument, context, env, seen);
  }
  if (expression.type === "Identifier") return classifyIdentifier(expression, context, env, seen);
  if (expression.type === "NewExpression") {
    const constructed = isPoolConstructor(expression, context, env.pgModules);
    if (constructed === true)
      return { kind: "pool", key: expression, variable: null, name: "pool" };
    if (constructed === "unresolved") return { kind: "unknown", reason: "pool-constructor" };
    const ctor = classify(expression.callee, context, env, seen);
    if (ctor.kind === "external") return { kind: "external", module: ctor.module, name: ctor.name };
    if (ctor.kind === "foreign") return { kind: "foreign" };
    return { kind: "other" };
  }
  if (expression.type === "CallExpression") {
    const req = moduleBindingKind(resolveModuleBinding(expression, context), env);
    return req ?? classifyCall(expression, context, env, seen);
  }
  if (expression.type === "MemberExpression") return classifyMember(expression, context, env, seen);
  if (
    expression.type === "Literal" ||
    expression.type === "TemplateLiteral" ||
    expression.type === "ObjectExpression" ||
    expression.type === "ArrayExpression"
  ) {
    return { kind: "other" };
  }
  return { kind: "unknown", reason: expression.type };
}

function poolHold(receiver, origin, context, env) {
  const kind = classify(receiver, context, env, new Set());
  if (kind.kind === "pool") {
    return { origin, poolKey: kind.key ?? kind.variable, unknownPool: false };
  }
  if (kind.kind === "unknown") return { origin, poolKey: null, unknownPool: true };
  return null;
}

function connectCheckout(expression, context, env) {
  let node = unwrapExpression(expression);
  if (node?.type === "AwaitExpression") node = unwrapExpression(node.argument);
  if (node?.type !== "CallExpression") return null;
  const callee = unwrapExpression(node.callee);
  if (callee?.type === "Identifier") {
    const target = classify(callee, context, env, new Set());
    if (target.kind === "local-function") {
      return require("./postgres-held-client-checkout").returnsCheckout(
        target.fn,
        node,
        context,
        env,
        connectCheckout,
      );
    }
    return null;
  }
  if (callee?.type !== "MemberExpression") return null;
  const method = memberPropertyName(callee);
  if (method === "connect") return poolHold(callee.object, node, context, env);
  if (method && method !== "call") {
    const prop = require("./postgres-held-client-calls").localObjectProperty(
      callee.object,
      method,
      context,
      new Set(),
    );
    const fn = prop?.value ? unwrapExpression(prop.value) : null;
    if (isFunction(fn)) {
      return require("./postgres-held-client-checkout").returnsCheckout(
        fn,
        node,
        context,
        env,
        connectCheckout,
      );
    }
    return null;
  }
  if (method !== "call") return null;
  const invoked = require("./postgres-held-client-pool").invokedCall(node, context, env);
  if (invoked?.method !== "connect") return null;
  if (invoked.type === "pool" && invoked.key != null) {
    return { origin: node, poolKey: invoked.key, unknownPool: false };
  }
  return { origin: node, poolKey: null, unknownPool: true };
}

module.exports = {
  annotationKind,
  calleeName,
  classify,
  connectCheckout,
  globalFetch,
  writtenBesides,
};
