"use strict";

const { DEFAULT_COMPONENT_NAME_PATTERN, DEFAULT_WRAPPERS } = require("./exported-components");
const {
  memberPropertyName,
  propertyName,
  staticComputedPropertyName,
} = require("./rules/ast-property-name");
const { unwrapExpression, unwrapTransparentParent } = require("./rules/async-ast");
const { resolveRuntimeVariable } = require("./rules/async-target-bindings");

const COMPONENT_NAME_PATTERN = new RegExp(DEFAULT_COMPONENT_NAME_PATTERN);
const COMPONENT_WRAPPERS = new Set(DEFAULT_WRAPPERS);
const OBJECT_MUTATORS = new Set(["assign", "defineProperties", "defineProperty", "setPrototypeOf"]);
const REFLECT_MUTATORS = new Set(["defineProperty", "deleteProperty", "set", "setPrototypeOf"]);

function isComponentName(name) {
  return typeof name === "string" && COMPONENT_NAME_PATTERN.test(name);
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
    return isComponentName(propertyName(parent.key));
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

function excludedPatternKeys(pattern) {
  const excluded = new Set();
  for (const prop of pattern.properties) {
    if (prop.type !== "Property") continue;
    const key = prop.computed ? staticComputedPropertyName(prop.key) : propertyName(prop.key);
    if (key) excluded.add(key);
  }
  return excluded;
}

function ownPropsFromParameter(def) {
  const fn = def.node;
  if (!isComponentFunction(fn)) return null;
  const param = propsParameter(fn);
  const isDefaulted = param?.type === "AssignmentPattern";
  const pattern = isDefaulted ? param.left : param;
  const defaultExpression = isDefaulted ? param.right : null;
  if (pattern === def.name) {
    return { defaultExpression, excludedKeys: new Set() };
  }
  if (isObjectRestBinding(pattern, def.name)) {
    return { defaultExpression, excludedKeys: excludedPatternKeys(pattern) };
  }
  return null;
}

function isWriteTarget(node) {
  let current = unwrapTransparentParent(node);
  for (;;) {
    const parent = current.parent;
    if (parent.type === "AssignmentExpression") return parent.left === current;
    if (parent.type === "UpdateExpression") return true;
    if (parent.type === "UnaryExpression") return parent.operator === "delete";
    if (parent.type === "ForInStatement" || parent.type === "ForOfStatement") {
      return parent.left === current;
    }
    if (
      (parent.type === "Property" && parent.value === current) ||
      (parent.type === "AssignmentPattern" && parent.left === current) ||
      parent.type === "ObjectPattern" ||
      parent.type === "ArrayPattern" ||
      parent.type === "RestElement"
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
    if (init?.type !== "Identifier") return null;
    const resolved = resolveOwnProps(init, context, visited);
    if (!resolved) return null;
    for (const key of excludedPatternKeys(def.node.id)) {
      resolved.excludedKeys.add(key);
    }
    return resolved;
  }
  return null;
}

module.exports = {
  resolveOwnProps,
};
