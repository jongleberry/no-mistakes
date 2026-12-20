"use strict";

const { literalString } = require("./ast-property-name");
const { resolveRuntimeVariable } = require("./async-target-bindings");

function unwrap(node) {
  let current = node;
  while (
    current &&
    (current.type === "TSAsExpression" ||
      current.type === "TSTypeAssertion" ||
      current.type === "TSSatisfiesExpression" ||
      current.type === "TSNonNullExpression" ||
      current.type === "ChainExpression" ||
      current.type === "ParenthesizedExpression")
  ) {
    current = current.expression;
  }
  return current;
}

function identName(node) {
  const value = unwrap(node);
  return value && value.type === "Identifier" ? value.name : null;
}

function propName(member) {
  if (!member || member.type !== "MemberExpression" || member.optional) return null;
  if (!member.computed && member.property.type === "Identifier") return member.property.name;
  if (
    member.computed &&
    member.property.type === "Literal" &&
    typeof member.property.value === "string"
  ) {
    return member.property.value;
  }
  return null;
}

function importBinding(node, imports, context) {
  const value = unwrap(node);
  if (value?.type !== "Identifier") return null;
  const variable = resolveRuntimeVariable(value, context);
  return variable ? (imports.get(variable) ?? null) : null;
}

function isPoolNew(node, imports, env, context) {
  const value = unwrap(node);
  if (!value || value.type !== "NewExpression") return false;
  const callee = unwrap(value.callee);
  if (callee?.type === "Identifier") {
    const binding = importBinding(callee, imports, context);
    return Boolean(binding && env.pgModules.has(binding.source) && binding.imported === "Pool");
  }
  if (callee?.type === "MemberExpression" && propName(callee) === "Pool") {
    const binding = importBinding(callee.object, imports, context);
    return Boolean(
      binding &&
      env.pgModules.has(binding.source) &&
      (binding.kind === "namespace" || binding.kind === "default"),
    );
  }
  return false;
}

function isFactoryCall(node, imports, locals, env, context) {
  const value = unwrap(node);
  if (!value || value.type !== "CallExpression") return false;
  const name = identName(value.callee);
  if (!name || !env.poolFactories.has(name) || locals.has(name)) return false;
  const binding = importBinding(value.callee, imports, context);
  return !binding || !env.pgModules.has(binding.source);
}

function connectPoolName(node, pools) {
  const value = unwrap(node);
  if (!value || value.type !== "AwaitExpression") return null;
  const call = unwrap(value.argument);
  if (!call || call.type !== "CallExpression" || call.optional) return null;
  const callee = unwrap(call.callee);
  const pool = identName(callee?.object);
  return propName(callee) === "connect" && pools.has(pool) ? pool : null;
}

function releaseName(node) {
  const value = unwrap(node);
  const expr =
    value?.type === "ExpressionStatement"
      ? unwrap(value.expression)
      : value?.type === "AwaitExpression"
        ? unwrap(value.argument)
        : value;
  const call = expr?.type === "AwaitExpression" ? unwrap(expr.argument) : expr;
  if (!call || call.type !== "CallExpression" || call.optional) return null;
  const callee = unwrap(call.callee);
  if (propName(callee) !== "release") return null;
  return identName(callee.object);
}

function collectImports(ast, context) {
  const imports = new Map();
  const record = (identifier, info) => {
    const variable = resolveRuntimeVariable(identifier, context);
    if (variable) imports.set(variable, info);
  };
  for (const raw of ast.body ?? []) {
    const stmt = raw.type === "ExportNamedDeclaration" ? raw.declaration : raw;
    if (stmt?.type === "TSImportEqualsDeclaration") {
      if (stmt.importKind === "type" || !stmt.id?.name) continue;
      const ref = stmt.moduleReference;
      if (ref?.type !== "TSExternalModuleReference") continue;
      const source = literalString(unwrap(ref.expression));
      if (typeof source === "string") {
        record(stmt.id, { source, imported: "*", kind: "namespace" });
      }
      continue;
    }
    if (stmt?.type !== "ImportDeclaration" || !stmt.source || stmt.importKind === "type") continue;
    const source = stmt.source.value;
    for (const spec of stmt.specifiers ?? []) {
      if (spec.importKind === "type") continue;
      if (spec.type === "ImportSpecifier") {
        record(spec.local, {
          source,
          imported: spec.imported.name || spec.imported.value,
          kind: "named",
        });
      } else if (spec.type === "ImportDefaultSpecifier") {
        record(spec.local, { source, imported: "default", kind: "default" });
      } else if (spec.type === "ImportNamespaceSpecifier") {
        record(spec.local, { source, imported: "*", kind: "namespace" });
      }
    }
  }
  return imports;
}

function collectLocals(ast) {
  const locals = new Set();
  const visit = (node) => {
    if (!node || typeof node !== "object") return;
    if (node.type === "FunctionDeclaration" && node.id) locals.add(node.id.name);
    if (node.type === "ClassDeclaration" && node.id) locals.add(node.id.name);
    if (
      node.type === "VariableDeclarator" &&
      node.id?.type === "Identifier" &&
      (node.init?.type === "FunctionExpression" || node.init?.type === "ArrowFunctionExpression")
    ) {
      locals.add(node.id.name);
    }
    for (const key of Object.keys(node)) {
      if (key === "parent" || key === "loc" || key === "range") continue;
      const child = node[key];
      if (Array.isArray(child)) child.forEach(visit);
      else if (child && typeof child === "object" && child.type) visit(child);
    }
  };
  visit(ast);
  return locals;
}

function holdByName(holds, name) {
  return name ? holds.find((hold) => hold.name === name) : undefined;
}

function dropHold(holds, name) {
  const hold = holdByName(holds, name);
  if (!hold) return;
  for (let index = holds.length - 1; index >= 0; index -= 1) {
    if (holds[index].id === hold.id) holds.splice(index, 1);
  }
}

module.exports = {
  collectImports,
  collectLocals,
  connectPoolName,
  dropHold,
  holdByName,
  identName,
  importBinding,
  isFactoryCall,
  isPoolNew,
  propName,
  releaseName,
  unwrap,
};
