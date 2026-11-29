"use strict";

const { unwrapTransparentParent } = require("./async-ast");
const { childNodes, resolveVariable, unwrapTs } = require("./postgres-query-text");

function isFunction(node) {
  return (
    node?.type === "ArrowFunctionExpression" ||
    node?.type === "FunctionExpression" ||
    node?.type === "FunctionDeclaration"
  );
}

function isReassigned(variable) {
  return variable.references.some((reference) => reference.isWrite() && !reference.init);
}

function ownerBinding(owner, context) {
  if (owner.type === "FunctionDeclaration") {
    return context.sourceCode
      .getDeclaredVariables(owner)
      .find((variable) => variable.defs.some((def) => def.type === "FunctionName"));
  }
  const parent = unwrapTransparentParent(owner).parent;
  if (parent?.type !== "VariableDeclarator" || parent.parent.kind !== "const") return null;
  return resolveVariable(parent.id, context);
}

function parameterIndex(definition) {
  return definition.node.params.findIndex(
    (param) =>
      param === definition.name ||
      (param.type === "AssignmentPattern" && param.left === definition.name),
  );
}

function parameterCalls(identifier, source, context) {
  const parameter = resolveVariable(identifier, context);
  const definition = parameter?.defs.length === 1 ? parameter.defs[0] : null;
  if (definition?.type !== "Parameter" || isReassigned(parameter)) return [];

  const owner = definition.node;
  const index = parameterIndex(definition);
  if (index < 0) return [];
  const sourceBinding = resolveVariable(unwrapTs(source), context);
  const sourceDefinition = sourceBinding?.defs[0];
  const sourceIndex =
    sourceDefinition?.type === "Parameter" &&
    sourceDefinition.node === owner &&
    sourceBinding.defs.length === 1 &&
    !isReassigned(sourceBinding)
      ? parameterIndex(sourceDefinition)
      : -1;
  const binding = ownerBinding(owner, context);
  if (!binding || binding.defs.length !== 1 || isReassigned(binding)) return [];

  const argumentsAtCalls = [];
  for (const reference of binding.references) {
    const callee = unwrapTransparentParent(reference.identifier);
    const call = callee.parent;
    if (call?.type !== "CallExpression" || call.callee !== callee || call.optional) continue;
    const argument = call.arguments[index];
    if (
      !argument ||
      call.arguments
        .slice(0, Math.max(index, sourceIndex) + 1)
        .some((arg) => arg.type === "SpreadElement")
    )
      continue;
    argumentsAtCalls.push({ call, argument, collection: call.arguments[sourceIndex] });
  }
  return argumentsAtCalls;
}

function mappedParameterCalls({ callback, source }, context) {
  callback = unwrapTs(callback);
  if (!isFunction(callback)) return parameterCalls(callback, source, context);

  const identifiers = new Set();
  const calls = [];
  function visit(node) {
    if (isFunction(node)) return;
    if (node.type === "CallExpression") {
      const identifier = unwrapTs(node.callee);
      if (identifier?.type === "Identifier") {
        const binding = resolveVariable(identifier, context);
        if (binding && !identifiers.has(binding)) {
          identifiers.add(binding);
          calls.push(...parameterCalls(identifier, source, context));
        }
      }
    }
    for (const child of childNodes(node)) visit(child);
  }
  visit(callback.body);
  return calls;
}

module.exports = { mappedParameterCalls };
