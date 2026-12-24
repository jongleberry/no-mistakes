"use strict";

const { unwrapExpression, unwrapTransparentParent } = require("./async-ast");
const { stringMemberPropertyName } = require("./ast-property-name");
const { isReassigned, stableConstInitializer } = require("./async-target-bindings");
const { staticKeyName } = require("./postgres-no-async-sql-builder-types");
const { resolveModuleBinding } = require("./postgres-module-binding");
const { isRelativeSpecifier } = require("./postgres-scoped-executors");
const { resolveVariable } = require("./postgres-query-text");

function hasConfiguredModuleProvenance(binding, options) {
  return Boolean(
    binding &&
    (binding.source === options.importSpecifier ||
      (binding.status === "unresolved" && !binding.source)),
  );
}

function factoryModuleBinding(node, context, seen = new Set()) {
  const expression = unwrapExpression(node);
  const direct = resolveModuleBinding(expression, context);
  if (direct) return direct;
  if (expression.type === "AwaitExpression") {
    return factoryModuleBinding(expression.argument, context, seen);
  }
  if (expression.type === "CallExpression" || expression.type === "NewExpression") {
    const callee = unwrapExpression(expression.callee);
    const target = callee.type === "MemberExpression" ? callee.object : callee;
    return factoryModuleBinding(target, context, seen);
  }
  const init = stableConstInitializer(expression, context, seen);
  return init ? factoryModuleBinding(init, context, seen) : null;
}

function destructuredFactoryWrapper(node, context) {
  if (node.type !== "Identifier" || isReassigned(node, context)) return null;
  const variable = resolveVariable(node, context);
  const definition = variable?.defs.length === 1 ? variable.defs[0] : null;
  if (
    definition?.type !== "Variable" ||
    definition.parent.kind !== "const" ||
    definition.node.id.type !== "ObjectPattern" ||
    !definition.node.init
  ) {
    return null;
  }
  const property = definition.node.id.properties.find(
    (item) => item.type === "Property" && item.value === definition.name,
  );
  const name = property ? staticKeyName(property) : null;
  if (!name) return null;
  return { name, provenance: factoryModuleBinding(definition.node.init, context) };
}

function transactionCallback(fn, context, options) {
  const callback = unwrapTransparentParent(fn);
  const call = callback.parent;
  if (call?.type !== "CallExpression" || call.arguments.at(-1) !== callback) return false;
  const callee = unwrapExpression(call.callee);
  const member = callee.type === "MemberExpression";
  const binding = resolveModuleBinding(member ? callee.object : callee, context);
  if (binding && (!member || binding.kind === "namespace")) {
    const name = member ? stringMemberPropertyName(callee) : binding.name;
    if (!options.transactionCallbackNames.includes(name)) return false;
    if (binding.source === options.importSpecifier) {
      return binding.status === "resolved" ? true : "unresolved";
    }
    if (
      isRelativeSpecifier(binding.source) ||
      (binding.status === "unresolved" && !binding.source)
    ) {
      return "unresolved";
    }
    return false;
  }
  if (member) {
    const name = stringMemberPropertyName(callee);
    if (!options.transactionCallbackNames.includes(name)) return false;
    return hasConfiguredModuleProvenance(factoryModuleBinding(callee.object, context), options)
      ? "unresolved"
      : false;
  }
  const destructured = destructuredFactoryWrapper(callee, context);
  return destructured &&
    options.transactionCallbackNames.includes(destructured.name) &&
    hasConfiguredModuleProvenance(destructured.provenance, options)
    ? "unresolved"
    : false;
}

module.exports = { destructuredFactoryWrapper, transactionCallback };
