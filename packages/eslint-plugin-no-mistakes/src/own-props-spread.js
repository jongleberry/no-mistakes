"use strict";

const { memberPropertyName } = require("./rules/ast-property-name");
const { unwrapExpression, unwrapTransparentParent } = require("./rules/async-ast");
const { resolveRuntimeVariable } = require("./rules/async-target-bindings");

const COMPONENT_WRAPPERS = new Set(["forwardRef", "memo", "observer"]);
const OBJECT_MUTATORS = new Set(["assign", "defineProperties", "defineProperty", "setPrototypeOf"]);
const REFLECT_MUTATORS = new Set(["defineProperty", "set", "setPrototypeOf"]);

function isComponentName(name) {
  return typeof name === "string" && /^[A-Z]/.test(name);
}

function isComponentWrapperCall(call, arg) {
  if (call?.type !== "CallExpression" || call.arguments[0] !== arg) return false;
  const callee = unwrapExpression(call.callee);
  const name = callee?.type === "Identifier" ? callee.name : memberPropertyName(callee);
  return COMPONENT_WRAPPERS.has(name);
}

function isComponentFunction(fn) {
  if (fn.generator) return false;
  if (fn.type === "FunctionDeclaration") {
    return Boolean(fn.id && isComponentName(fn.id.name));
  }
  let current = unwrapTransparentParent(fn);
  let wrapped = false;
  while (isComponentWrapperCall(current.parent, current)) {
    wrapped = true;
    current = unwrapTransparentParent(current.parent);
  }
  if (wrapped) return true;
  const parent = current.parent;
  if (parent?.type === "VariableDeclarator" && parent.init === current) {
    return parent.id?.type === "Identifier" && isComponentName(parent.id.name);
  }
  if (parent?.type === "Property" && parent.value === current && !parent.computed) {
    return parent.key?.type === "Identifier" && isComponentName(parent.key.name);
  }
  if (
    parent?.type === "AssignmentExpression" &&
    parent.right === current &&
    parent.operator === "="
  ) {
    const name =
      parent.left.type === "Identifier" ? parent.left.name : memberPropertyName(parent.left);
    return isComponentName(name);
  }
  return (
    parent?.type === "ReturnStatement" &&
    fn.type === "FunctionExpression" &&
    Boolean(fn.id && isComponentName(fn.id.name))
  );
}

function propsParameter(fn) {
  const first = fn.params[0];
  return first?.type === "Identifier" && first.name === "this" ? fn.params[1] : first;
}

function isObjectRestBinding(pattern, identifier) {
  return (
    pattern?.type === "ObjectPattern" &&
    pattern.properties.some((prop) => prop.type === "RestElement" && prop.argument === identifier)
  );
}

function ownPropsFromParameter(def) {
  const fn = def.node;
  if (!isComponentFunction(fn)) return null;
  const param = propsParameter(fn);
  const isDefaulted = param?.type === "AssignmentPattern";
  const pattern = isDefaulted ? param.left : param;
  if (pattern === def.name || isObjectRestBinding(pattern, def.name)) {
    return { defaultExpression: isDefaulted ? param.right : null };
  }
  return null;
}

function isWriteTarget(node) {
  let current = unwrapTransparentParent(node);
  for (;;) {
    const parent = current.parent;
    if (parent.type === "AssignmentExpression") return parent.left === current;
    if (
      (parent.type === "Property" && parent.value === current) ||
      (parent.type === "AssignmentPattern" && parent.left === current) ||
      parent.type === "ObjectPattern" ||
      parent.type === "ArrayPattern"
    ) {
      current = parent;
      continue;
    }
    return false;
  }
}

function isMutatorCallTarget(target) {
  const call = target.parent;
  if (call?.type !== "CallExpression" || call.arguments[0] !== target) return false;
  const callee = unwrapExpression(call.callee);
  const method = memberPropertyName(callee);
  if (!method) return false;
  const object = unwrapExpression(callee.object);
  if (object?.type !== "Identifier") return false;
  return (
    (object.name === "Object" && OBJECT_MUTATORS.has(method)) ||
    (object.name === "Reflect" && REFLECT_MUTATORS.has(method))
  );
}

function aliasTargetIdentifier(target) {
  const parent = target.parent;
  if (parent?.type === "VariableDeclarator" && parent.init === target) {
    return parent.id?.type === "Identifier" ? parent.id : null;
  }
  if (
    parent?.type === "AssignmentExpression" &&
    parent.right === target &&
    parent.operator === "="
  ) {
    return parent.left?.type === "Identifier" ? parent.left : null;
  }
  return null;
}

function isVariableModified(variable, context, seen = new Set(), checkReassignment = true) {
  seen.add(variable);
  for (const ref of variable.references) {
    if (ref.isWrite()) {
      if (checkReassignment && !ref.init) return true;
      continue;
    }
    const target = unwrapTransparentParent(ref.identifier);
    if (
      target.parent?.type === "MemberExpression" &&
      target.parent.object === target &&
      isWriteTarget(target.parent)
    ) {
      return true;
    }
    if (isMutatorCallTarget(target)) return true;
    const aliasId = aliasTargetIdentifier(target);
    if (aliasId) {
      const alias = resolveRuntimeVariable(aliasId, context);
      if (alias && !seen.has(alias) && isVariableModified(alias, context, seen, false)) {
        return true;
      }
    }
  }
  return false;
}

function resolveOwnProps(identifier, context, visited = new Set()) {
  const variable = resolveRuntimeVariable(identifier, context);
  if (!variable || variable.defs.length !== 1 || visited.has(variable)) return null;
  if (isVariableModified(variable, context)) return null;
  visited.add(variable);
  const def = variable.defs[0];
  if (def.type === "Parameter") {
    return ownPropsFromParameter(def);
  }
  if (
    def.type === "Variable" &&
    def.parent?.kind === "const" &&
    isObjectRestBinding(def.node?.id, def.name)
  ) {
    const init = unwrapExpression(def.node.init);
    return init?.type === "Identifier" ? resolveOwnProps(init, context, visited) : null;
  }
  return null;
}

module.exports = {
  resolveOwnProps,
};
