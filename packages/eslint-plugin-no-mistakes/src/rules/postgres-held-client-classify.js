"use strict";

const { isFunction, unwrapExpression } = require("./async-ast");
const { literalString, memberPropertyName } = require("./ast-property-name");
const { resolveVariable, resolveRuntimeVariable } = require("./async-target-bindings");
const { isPoolConstructor } = require("./postgres-pool-constructor");

function writtenBesides(variable, identifier) {
  if (!variable) return false;
  return variable.references.some(
    (reference) => reference.isWrite() && !reference.init && reference.identifier !== identifier,
  );
}

function importBindingSource(definition) {
  if (definition?.type !== "ImportBinding") return null;
  const node = definition.node;
  if (node?.type === "TSImportEqualsDeclaration") {
    const reference = node.moduleReference;
    const source =
      reference?.type === "TSExternalModuleReference"
        ? literalString(unwrapExpression(reference.expression))
        : null;
    return source ? { module: source, name: node.id?.name, namespace: true } : null;
  }
  const source = definition.parent?.source?.value;
  if (typeof source !== "string") return null;
  if (node.type === "ImportNamespaceSpecifier") {
    return { module: source, name: node.local?.name, namespace: true };
  }
  if (node.type === "ImportDefaultSpecifier") {
    return { module: source, name: "default", namespace: false, defaultImport: true };
  }
  const imported = node.imported;
  const name =
    imported?.type === "Identifier"
      ? imported.name
      : imported?.value != null
        ? String(imported.value)
        : node.local?.name;
  return name ? { module: source, name: String(name) } : null;
}

function typeModule(typeNode, context, env, seen = new Set()) {
  if (typeNode?.type !== "TSTypeReference" || seen.has(typeNode)) return null;
  seen.add(typeNode);
  const nameNode = typeNode.typeName;
  if (nameNode?.type === "Identifier") {
    const variable = resolveVariable(nameNode, context);
    const definition = variable?.defs.find((item) => item.type === "ImportBinding");
    const imported = importBindingSource(definition);
    if (imported && !imported.namespace) return { module: imported.module, name: imported.name };
    const alias = variable?.defs.find((item) => item.type === "Type");
    const aliasType = alias?.node?.type === "TSTypeAliasDeclaration" ? alias.node.typeAnnotation : null;
    return aliasType ? typeModule(aliasType, context, env, seen) : null;
  }
  if (
    nameNode?.type === "TSQualifiedName" &&
    nameNode.left?.type === "Identifier" &&
    nameNode.right?.type === "Identifier"
  ) {
    const variable = resolveVariable(nameNode.left, context);
    const imported = importBindingSource(variable?.defs.find((item) => item.type === "ImportBinding"));
    return imported ? { module: imported.module, name: nameNode.right.name } : null;
  }
  return null;
}

function annotationKind(identifier, context, env) {
  const type = typeModule(identifier?.typeAnnotation?.typeAnnotation, context, env);
  if (!type) return null;
  if (env.pgModules.has(type.module)) {
    if (type.name === "Pool") return { kind: "pool" };
    if (type.name === "PoolClient" || type.name === "Client") return { kind: "postgres-client" };
    return { kind: "postgres" };
  }
  if (env.externalModules.has(type.module)) {
    return { kind: "external", module: type.module, name: type.name };
  }
  return { kind: "other" };
}

function adoptPool(kind, variable, name) {
  if (kind?.kind === "pool" && !kind.variable) {
    return { kind: "pool", variable, key: variable, name };
  }
  return kind;
}

function isConcrete(kind) {
  return Boolean(kind && kind.kind !== "unknown");
}

function globalFetch(node, context) {
  if (node?.type !== "Identifier" || node.name !== "fetch") return false;
  const variable = resolveRuntimeVariable(node, context);
  if (!variable || variable.defs.length === 0) return true;
  return variable.defs.every((definition) => definition.type === "ImplicitGlobalVariable");
}

function calleeName(node) {
  const callee = unwrapExpression(node);
  if (callee?.type === "Identifier") return callee.name;
  if (callee?.type === "MemberExpression") return memberPropertyName(callee);
  return null;
}

function returnsPool(fn, context, env) {
  if (!isFunction(fn) || env.functionStack.has(fn)) return false;
  env.functionStack.add(fn);
  try {
    if (fn.body && fn.body.type !== "BlockStatement") {
      return classify(fn.body, context, env, new Set()).kind === "pool";
    }
    let found = false;
    const keys = context.sourceCode?.visitorKeys ?? {};
    const walk = (node) => {
      if (!node || found || (isFunction(node) && node !== fn)) return;
      if (node.type === "ReturnStatement" && node.argument) {
        if (classify(node.argument, context, env, new Set()).kind === "pool") found = true;
      }
      for (const key of keys[node.type] ?? []) {
        const value = node[key];
        if (Array.isArray(value)) value.forEach(walk);
        else if (value?.type) walk(value);
      }
    };
    walk(fn.body);
    return found;
  } finally {
    env.functionStack.delete(fn);
  }
}

function classifyCall(node, context, env, seen) {
  const callee = unwrapExpression(node.callee);
  if (!callee) return { kind: "unknown", reason: "call" };
  if (callee.type === "MemberExpression" && memberPropertyName(callee) === "connect") {
    const receiver = classify(callee.object, context, env, seen);
    if (receiver.kind === "pool") return { kind: "postgres-client" };
    if (receiver.kind === "unknown") return { kind: "unknown", reason: "connect" };
    if (receiver.kind === "external") {
      return { kind: "external", module: receiver.module, name: "connect" };
    }
    return { kind: "other" };
  }
  const name = calleeName(callee);
  if (name && env.poolFactories.has(name)) return { kind: "pool", key: node, variable: null, name };
  if (callee.type === "Identifier" && globalFetch(callee, context)) {
    return { kind: "external", module: null, name: "fetch" };
  }
  if (callee.type === "Identifier") {
    const target = classify(callee, context, env, seen);
    if (target.kind === "local-function") {
      return returnsPool(target.fn, context, env)
        ? { kind: "pool", key: node, variable: null }
        : { kind: "unknown", reason: "local-call" };
    }
    if (target.kind === "foreign" || target.kind === "external") return target;
    if (
      target.kind === "other" ||
      target.kind === "postgres" ||
      target.kind === "postgres-constructor" ||
      target.kind === "postgres-client" ||
      target.kind === "held-client"
    ) {
      return { kind: "other" };
    }
    return { kind: "unknown", reason: "call" };
  }
  if (callee.type === "MemberExpression") {
    const object = classify(callee.object, context, env, seen);
    if (object.kind === "foreign") return { kind: "foreign" };
    if (object.kind === "external") {
      return { kind: "external", module: object.module, name: memberPropertyName(callee) };
    }
    if (object.kind === "unknown") return { kind: "unknown", reason: "member-call" };
    return { kind: "other" };
  }
  return { kind: "unknown", reason: "call" };
}

function classifyMember(node, context, env, seen) {
  if (!memberPropertyName(node)) return { kind: "unknown", reason: "computed" };
  const object = classify(node.object, context, env, seen);
  if (object.kind === "external") {
    return { kind: "external", module: object.module, name: memberPropertyName(node) };
  }
  if (object.kind === "foreign") return { kind: "foreign" };
  if (object.kind === "unknown") return { kind: "unknown", reason: "member" };
  if (
    memberPropertyName(node) === "Pool" &&
    (object.kind === "postgres" || object.kind === "postgres-constructor")
  ) {
    return { kind: "postgres-constructor", name: "Pool" };
  }
  return { kind: "other" };
}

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
    if (annotated?.kind === "pool") return { kind: "pool", variable, key: variable, name: node.name };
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
    if (constructed === true) return { kind: "pool", key: expression, variable: null, name: "pool" };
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
