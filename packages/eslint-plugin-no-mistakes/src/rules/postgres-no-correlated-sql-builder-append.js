"use strict";

const { literalString } = require("./module-mock-helpers");
const { childNodes, resolveVariable, unwrapTs } = require("./postgres-query-text");
const { appendInvocation } = require("./postgres-no-correlated-sql-builder-invocation");

function isFunction(node) {
  return (
    node?.type === "FunctionDeclaration" ||
    node?.type === "FunctionExpression" ||
    node?.type === "ArrowFunctionExpression"
  );
}

function staticMemberName(node) {
  if (node?.type !== "MemberExpression") {
    return null;
  }
  if (!node.computed) return node.property.name;
  return literalString(unwrapTs(node.property));
}

function sqlPiece(node, tags) {
  const value = unwrapTs(node);
  if (value.type === "Literal" && typeof value.value === "string") return true;
  if (value.type === "TemplateLiteral") return true;
  if (value.type !== "TaggedTemplateExpression") return false;
  const tag = unwrapTs(value.tag);
  if (tag?.type === "Identifier") return tags.has(tag.name);
  const name = staticMemberName(tag);
  return Boolean(name && tags.has(name));
}

function directAppend(call, methods, fluentMethods, tags, parameterName, context) {
  const invoked = appendInvocation(call, methods, fluentMethods, context);
  if (!invoked) return null;
  const piece = unwrapTs(invoked.piece);
  if (parameterName)
    return piece?.type === "Identifier" && piece.name === parameterName ? invoked : null;
  return sqlPiece(piece, tags) ? invoked : null;
}

function returnedCall(func) {
  if (func.body.type !== "BlockStatement") return unwrapTs(func.body);
  const statement = func.body.body.length === 1 ? func.body.body[0] : null;
  if (statement?.type !== "ReturnStatement") return null;
  return unwrapTs(statement.argument);
}

function functionFromBinding(identifier, context) {
  const variable = resolveVariable(identifier, context);
  if (!variable) {
    return null;
  }
  if (variable.defs.length !== 1) {
    return null;
  }
  const definition = variable.defs[0];
  if (definition.type === "FunctionName") {
    return isFunction(definition.node) ? definition.node : null;
  }
  if (definition.type !== "Variable" || definition.parent.kind !== "const") {
    return null;
  }
  const init = unwrapTs(definition.node.init);
  return isFunction(init) ? init : null;
}

function forwarderAppend(call, methods, fluentMethods, tags, context) {
  const callee = unwrapTs(call.callee);
  if (callee?.type !== "Identifier") {
    return null;
  }
  if (call.arguments.length !== 1 || call.arguments[0].type === "SpreadElement") {
    return null;
  }
  if (!sqlPiece(call.arguments[0], tags)) {
    return null;
  }
  const func = functionFromBinding(callee, context);
  const inner =
    func && func.params.length === 1 && func.params[0].type === "Identifier"
      ? returnedCall(func)
      : null;
  if (inner?.type === "CallExpression") {
    const result = directAppend(inner, methods, fluentMethods, tags, func.params[0].name, context);
    return result ? { ...result, optional: Boolean(call.optional || result.optional) } : null;
  }
  return null;
}

function findAppends(node, methods, fluentMethods, tags, context) {
  const builders = new Map();
  const unknown = [];
  const visit = (current) => {
    if (isFunction(current)) {
      return;
    }
    if (current.type === "CallExpression") {
      const target =
        directAppend(current, methods, fluentMethods, tags, null, context) ||
        forwarderAppend(current, methods, fluentMethods, tags, context);
      if (target) {
        const variable = resolveVariable(target.object, context);
        // One guard contributes once per actual receiver binding, in source order.
        if (variable) {
          if (!builders.has(variable)) {
            builders.set(variable, {
              object: target.object,
              call: current,
              optional: target.optional,
            });
          }
        } else unknown.push(current);
      }
    }
    for (const child of childNodes(current)) visit(child);
  };
  visit(node);
  return { builders: [...builders.values()], unknown };
}

module.exports = {
  findAppends,
};
