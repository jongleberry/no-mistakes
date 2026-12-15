"use strict";

const { binding, key, imported, globalName, unwrap } = require("./local-policy");

function projection(id, context) {
  const path = [];
  for (let cur = id; cur.parent; cur = cur.parent) {
    const parent = cur.parent;
    if (parent.type === "Property") path.unshift(key(context, parent));
    else if (parent.type === "ArrayPattern") path.unshift(String(parent.elements.indexOf(cur)));
    else if (parent.type !== "ObjectPattern" && parent.type !== "AssignmentPattern") break;
  }
  return path;
}

function moduleMatch(target, source, name, path, exporting) {
  if (source !== target.source) return false;
  if (name === "*" || (name === "default" && path.length)) {
    if (!path.length) return exporting;
    if (path[0] === "default" && path.length === 2) return target.factories.includes(path[1]);
    return path.length === 1 && target.factories.includes(path[0]);
  }
  return !path.length && target.factories.includes(name);
}

function loader(context, callee) {
  if (globalName(context, callee, "require")) return true;
  const init = callee.type === "Identifier" ? binding(context, callee)?.defs[0]?.node.init : callee;
  if (init?.type !== "CallExpression" || init.callee.type !== "Identifier") return false;
  const maker = binding(context, init.callee)?.defs[0];
  const origin = maker && imported(maker);
  return origin?.name === "createRequire" && ["module", "node:module"].includes(origin.source);
}

// A direct synchronous invocation runs in the enclosing evaluation. Creating
// a generator only returns an iterator, so its body remains deferred.
function executionScope(scope) {
  let current = scope.variableScope;
  while (
    current.block.parent?.type === "CallExpression" &&
    current.block.parent.callee === current.block &&
    !current.block.generator &&
    !current.block.async
  )
    current = current.upper.variableScope;
  return current;
}

function afterInitializer(variable, ref, id) {
  return !variable.defs.some(
    (def) =>
      def.type === "Variable" &&
      def.node.init &&
      def.name.range[0] <= id.range[0] &&
      def.name.range[0] > ref.identifier.range[0] &&
      ["Program", "BlockStatement", "ExportNamedDeclaration"].includes(def.parent.parent.type),
  );
}

// Trace a requested property path backwards. A call marker consumes one wrapper
// return, keeping a factory's result distinct from the factory itself.
const CALL = Symbol("call");

function traceFactory(context, target, returns, node, exporting, writes) {
  let budget = 512;
  function identifier(id, path) {
    const variable = binding(context, id);
    if (!variable) return false;
    // A definite later assignment in the same statement list kills older
    // candidates. Conditional writes remain possible on just one branch.
    if (!writes.has(variable)) {
      writes.set(
        variable,
        variable.references.filter((ref) => !ref.init && ref.writeExpr).reverse(),
      );
    }
    for (const ref of writes.get(variable)) {
      if (ref.identifier.range[0] >= id.range[0] || !afterInitializer(variable, ref, id)) continue;
      const writeScope = executionScope(context.sourceCode.getScope(ref.identifier));
      let scope = context.sourceCode.getScope(id);
      while (scope && scope !== writeScope) scope = scope.upper;
      if (!scope) continue;
      if (trace(ref.writeExpr, [...projection(ref.identifier, context), ...path])) return true;
      const assignment = ref.identifier.parent;
      if (
        assignment.operator === "=" &&
        assignment.parent.type === "ExpressionStatement" &&
        context.sourceCode.getAncestors(id).includes(assignment.parent.parent) &&
        ["BlockStatement", "Program"].includes(assignment.parent.parent.type)
      )
        return false;
    }
    for (const def of variable.defs) {
      const origin = imported(def);
      if (origin && moduleMatch(target, origin.source, origin.name, path, exporting)) return true;
      if (def.type === "FunctionName" && trace(def.node, path)) return true;
      if (
        def.type === "Variable" &&
        trace(def.node.init, [...projection(def.name, context), ...path])
      )
        return true;
    }
    return false;
  }

  function call(value, path) {
    const callee = unwrap(value.callee);
    if (loader(context, callee))
      return moduleMatch(target, value.arguments[0]?.value, "default", path, exporting);
    if (callee.type === "MemberExpression" && key(context, callee) === "bind")
      return trace(callee.object, path);
    return trace(callee, [CALL, ...path]);
  }

  function trace(raw, path) {
    const value = unwrap(raw);
    if (!value || --budget < 0 || path.length > 32) return false;
    const [head, ...tail] = path;
    switch (value.type) {
      case "Identifier":
        return identifier(value, path);
      case "AwaitExpression":
        return trace(value.argument, path);
      case "AssignmentExpression":
        return trace(value.right, path);
      case "SequenceExpression":
        return trace(value.expressions.at(-1), path);
      case "LogicalExpression":
        return trace(value.left, path) || trace(value.right, path);
      case "ConditionalExpression":
        return trace(value.consequent, path) || trace(value.alternate, path);
      case "MemberExpression":
        return trace(value.object, [key(context, value), ...path]);
      case "ImportExpression":
        return moduleMatch(target, value.source.value, "*", path, exporting);
      case "CallExpression":
        return call(value, path);
      case "NewExpression":
        return globalName(context, value.callee, "Proxy") && trace(value.arguments[0], path);
      case "ArrayExpression":
        return typeof head === "string" && trace(value.elements[head], tail);
      case "ObjectExpression":
        return value.properties.some(
          (prop) =>
            prop.type === "Property" &&
            head != null &&
            key(context, prop) === head &&
            trace(prop.value, tail),
        );
      case "FunctionDeclaration":
      case "FunctionExpression":
      case "ArrowFunctionExpression":
        return (
          head === CALL &&
          (value.body.type === "BlockStatement"
            ? returns.get(value)?.some((result) => trace(result, tail))
            : trace(value.body, tail))
        );
      default:
        return false;
    }
  }
  return trace(node, []);
}

module.exports = { traceFactory, moduleMatch };
