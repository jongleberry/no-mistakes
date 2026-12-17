"use strict";

const { binding, key, imported, globalName, unwrap } = require("./local-policy");

const { selectedReturn } = require("./factory-paths");
const { reachingWrites } = require("./factory-writes");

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

// Only a direct const binding preserves the literal through every loop pass.
function guardLiteral(context, node) {
  let value = unwrap(node);
  if (value.type === "Identifier") {
    let reference;
    for (let scope = context.sourceCode.getScope(value); scope && !reference; scope = scope.upper) {
      reference = scope.references.find((ref) => ref.identifier === value);
    }
    const defs = reference?.resolved?.defs;
    const def = defs?.length === 1 ? defs[0] : null;
    if (def?.parent?.kind !== "const" || def.node.id.type !== "Identifier") return;
    value = unwrap(def.node.init);
  }
  if (value?.type === "Literal" && !value.regex) return value;
}

// Trace a requested property path backwards. A call marker consumes one wrapper
// return, keeping a factory's result distinct from the factory itself.

function traceFactory(context, target, returns, node, exporting, writes) {
  let budget = 512;
  const invocations = [];
  let iterations = [];
  function identifier(id, path) {
    const variable = binding(context, id);
    if (!variable) return false;
    const live =
      exporting &&
      id === node &&
      (id.parent.type === "ExportSpecifier" || variable.identifiers.includes(id));
    for (const ref of reachingWrites(context, variable, id, writes, returns, {
      live,
      invocations,
      iterations,
      path,
    })) {
      if (ref) {
        // Only the incoming binding value comes from the creating pass.
        // Assignments inside the active closure evaluate in the caller's pass.
        const frame = invocations.findLast(({ completed }) =>
          completed.includes(variable.scope.block),
        );
        const current = iterations;
        if (frame && !context.sourceCode.getAncestors(ref.identifier).includes(frame.fn)) {
          iterations = frame.creation.slice();
        }
        try {
          const remaining = ref.memberWrite
            ? path.slice(1)
            : [...projection(ref.identifier, context), ...path];
          if (trace(ref.writeExpr, remaining)) return true;
        } finally {
          iterations = current;
        }
        continue;
      }
      for (const def of variable.defs) {
        const origin = imported(def);
        if (origin && moduleMatch(target, origin.source, origin.name, path, exporting)) return true;
        if (def.type === "FunctionName" && trace(def.node, path)) return true;
      }
    }
    return false;
  }

  function call(value, path) {
    const callee = unwrap(value.callee);
    if (loader(context, callee))
      return moduleMatch(target, value.arguments[0]?.value, "default", path, exporting);
    if (callee.type === "MemberExpression" && key(context, callee) === "bind") {
      const [marker, ...tail] = path;
      if (!marker?.call) return trace(callee.object, path);
      const bound =
        value.arguments[0]?.type === "SpreadElement" ? value.arguments : value.arguments.slice(1);
      return trace(callee.object, [{ ...marker, args: [...bound, ...marker.args] }, ...tail]);
    }
    return trace(callee, [
      { call: value, args: value.arguments, iterations: iterations.slice() },
      ...path,
    ]);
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
      case "LogicalExpression": {
        const left = guardLiteral(context, value.left);
        if (!left) return trace(value.left, path) || trace(value.right, path);
        const takeRight =
          value.operator === "??"
            ? left.value == null
            : Boolean(left.value) === (value.operator === "&&");
        return takeRight && trace(value.right, path);
      }
      case "ConditionalExpression": {
        const test = guardLiteral(context, value.test);
        if (test) return trace(test.value ? value.consequent : value.alternate, path);
        return trace(value.consequent, path) || trace(value.alternate, path);
      }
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
        if (
          !head?.call ||
          invocations.some((frame) => frame.fn === value && frame.call === head.call)
        )
          return false;
        const skipped = [];
        const exit = selectedReturn(
          context,
          value,
          head.args,
          returns.get(value) ?? [],
          skipped,
          !tail.length,
        );
        // Captures are read when the wrapper runs, even when its value was
        // assigned on a previous pass. A call in a replayed RHS keeps that pass.
        const saved = iterations;
        iterations = head.iterations;
        invocations.push({
          fn: value,
          call: head.call,
          exit,
          skipped,
          creation: saved,
          completed: saved.slice(head.iterations.length),
        });
        try {
          return value.body.type === "BlockStatement"
            ? trace(exit?.argument, tail)
            : trace(value.body, tail);
        } finally {
          invocations.pop();
          iterations = saved;
        }
      default:
        return false;
    }
  }
  return trace(node, []);
}

module.exports = { traceFactory, moduleMatch };
