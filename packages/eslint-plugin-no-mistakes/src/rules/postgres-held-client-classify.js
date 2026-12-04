"use strict";

const { isFunction, unwrapExpression } = require("./async-ast");
const { memberPropertyName } = require("./ast-property-name");
const { resolveVariable } = require("./async-target-bindings");
const { isPoolConstructor } = require("./postgres-pool-constructor");
const {
  adoptPool,
  annotationKind,
  globalFetch,
  importBindingSource,
  isConcrete,
  writtenBesides,
} = require("./postgres-held-client-bindings");
const { calleeName, classifyCall, classifyMember } = require("./postgres-held-client-calls");

function classifyIdentifier(node, context, env, seen) {
  if (globalFetch(node, context)) return { kind: "external", module: null, name: "fetch" };
  const variable = resolveVariable(node, context);
  if (!variable) return { kind: "other" };
  if (env.held?.has(variable)) return { kind: "held-client", variable, name: node.name };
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
    const annotated = annotationKind(bindingId, context, env);
    if (annotated?.kind === "pool")
      return { kind: "pool", variable, key: variable, name: node.name };
    if (annotated) return { ...annotated, variable };
    return { kind: "unknown", reason: "parameter" };
  }
  if (definition.type === "FunctionName") return { kind: "local-function", fn: definition.node };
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
  if (expression.type === "CallExpression") return classifyCall(expression, context, env, seen);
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

function connectCheckout(expression, context, env) {
  let node = unwrapExpression(expression);
  if (node?.type === "AwaitExpression") node = unwrapExpression(node.argument);
  if (node?.type !== "CallExpression") return null;
  const callee = unwrapExpression(node.callee);
  if (callee?.type !== "MemberExpression" || memberPropertyName(callee) !== "connect") return null;
  const receiver = classify(callee.object, context, env, new Set());
  if (receiver.kind === "pool") {
    return { poolKey: receiver.key ?? receiver.variable, unknownPool: false };
  }
  if (receiver.kind === "unknown") return { poolKey: null, unknownPool: true };
  return null;
}

module.exports = {
  annotationKind,
  calleeName,
  classify,
  connectCheckout,
  globalFetch,
  writtenBesides,
};
