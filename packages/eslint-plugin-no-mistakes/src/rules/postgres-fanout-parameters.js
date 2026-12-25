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
  if (parent?.type !== "VariableDeclarator") return null;
  return resolveVariable(parent.id, context);
}

function parameterIndex(definition) {
  const params = definition.node.params;
  const first = params[0];
  const offset = first?.type === "Identifier" && first.name === "this" ? 1 : 0;
  return params
    .slice(offset)
    .findIndex(
      (param) =>
        param === definition.name ||
        (param.type === "AssignmentPattern" && param.left === definition.name),
    );
}

function collectionParameter(source, context) {
  const seen = new Set();
  let expression = unwrapTs(source);
  while (expression?.type === "Identifier") {
    const variable = resolveVariable(expression, context);
    if (variable?.defs.length !== 1 || seen.has(variable) || isReassigned(variable)) return null;
    seen.add(variable);
    const definition = variable.defs[0];
    if (definition.type === "Parameter") return definition;
    if (
      definition.type !== "Variable" ||
      definition.parent.kind !== "const" ||
      definition.node.id.type !== "Identifier"
    )
      return null;
    expression = unwrapTs(definition.node.init);
  }
  return null;
}

function argumentPrefix(argumentsList, limit, prefix = []) {
  for (const argument of argumentsList) {
    if (prefix.length === limit) break;
    if (argument?.type !== "SpreadElement") {
      prefix.push(argument);
      continue;
    }
    const spread = unwrapTs(argument.argument);
    if (spread?.type !== "ArrayExpression" || !argumentPrefix(spread.elements, limit, prefix)) {
      return null;
    }
  }
  return prefix;
}

function isStableOwner(binding) {
  const definition = binding.defs[0];
  return (
    !isReassigned(binding) &&
    (definition.type === "FunctionName" || definition.parent?.kind === "const")
  );
}

function parameterCalls(identifier, source, context) {
  const parameter = resolveVariable(identifier, context);
  const definition = parameter?.defs.length === 1 ? parameter.defs[0] : null;
  if (definition?.type !== "Parameter" || isReassigned(parameter)) return [];

  const owner = definition.node;
  const index = parameterIndex(definition);
  if (index < 0) return [];
  const sourceDefinition = collectionParameter(source, context);
  const sourceIndex = sourceDefinition?.node === owner ? parameterIndex(sourceDefinition) : -1;
  const binding = ownerBinding(owner, context);
  if (!binding || binding.defs.length !== 1) return [];
  const stable = isStableOwner(binding);

  const argumentsAtCalls = [];
  for (const reference of binding.references) {
    const callee = unwrapTransparentParent(reference.identifier);
    const call = callee.parent;
    if (call?.type !== "CallExpression" || call.callee !== callee) continue;
    const args = argumentPrefix(call.arguments, Math.max(index, sourceIndex) + 1);
    if (!args || !stable) {
      argumentsAtCalls.push({ call, unresolved: true });
      continue;
    }
    const argument = args[index];
    if (!argument) continue;
    argumentsAtCalls.push({ call, argument, collection: args[sourceIndex] });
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

module.exports = { mappedParameterCalls, ownerBinding };
