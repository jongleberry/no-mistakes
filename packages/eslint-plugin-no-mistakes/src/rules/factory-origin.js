"use strict";

const { binding, staticValue, key, imported, globalName, unwrap } = require("./local-policy");

const { selectedReturn } = require("./factory-paths");
const { reachingWrites } = require("./factory-writes");
const { collectPropertyWrites, excludedAfter } = require("./factory-property-writes");

const {
  traceObject,
  projection,
  moduleMatch,
  guardLiteral,
  defaultValue,
  restExcluded,
} = require("./factory-projection");

// Trace a requested property path backwards. A call marker consumes one wrapper
// return, keeping a factory's result distinct from the factory itself.

function traceFactory(context, target, returns, node, exporting, writes) {
  let budget = 512;
  const invocations = [];
  let iterations = [];
  function identifier(id, path) {
    const variable = binding(context, id);
    if (!variable) return false;
    let overwritten = new Map();
    if (exporting && !path.length) {
      const checked = collectPropertyWrites(context, variable, id, returns, trace);
      if (checked.exposed) return true;
      overwritten = checked.overwritten;
    }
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
          const fallback = defaultValue(context, ref);
          if (fallback && trace(fallback, path)) return true;
          const remaining = ref.memberWrite
            ? path.slice(1)
            : [...projection(ref.identifier, context), ...path];
          const rest = restExcluded(context, ref.identifier, excluded);
          const overrides = remaining.length
            ? rest
            : excludedAfter(context, ref, returns, overwritten, rest);
          if (trace(ref.writeExpr, remaining, overrides)) return true;
        } finally {
          iterations = current;
        }
        continue;
      }
      for (const def of variable.defs) {
        const origin = imported(def);
        if (path[0] === makerMarker)
          return (
            origin?.name === "createRequire" && ["module", "node:module"].includes(origin.source)
          );
        if (origin && moduleMatch(target, origin.source, origin.name, path, exporting, excluded))
          return true;
        if (def.type === "FunctionName" && trace(def.node, path)) return true;
      }
    }
    return false;
  }

  const makerMarker = Symbol("createRequire");
  const loaderMarker = Symbol("loader");
  function call(value, path) {
    const callee = unwrap(value.callee);
    if (path[0] === loaderMarker) return trace(callee, [makerMarker]);
    const source = staticValue(value.arguments[0]);
    if (
      source === target.source &&
      (globalName(context, callee, "require") || trace(callee, [loaderMarker]))
    )
      return moduleMatch(
        target,
        source,
        exporting && !path.length ? "*" : "default",
        path,
        exporting,
        excluded,
      );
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

  let excluded;
  function trace(raw, path, overrides = excluded) {
    const previous = excluded;
    excluded = overrides;
    try {
      return visit(raw, path);
    } finally {
      excluded = previous;
    }
  }

  function visit(raw, path) {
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
        return moduleMatch(target, staticValue(value.source), "*", path, exporting, excluded);
      case "CallExpression":
        return call(value, path);
      case "NewExpression":
        return globalName(context, value.callee, "Proxy") && trace(value.arguments[0], path);
      case "ArrayExpression":
        return typeof head === "string" && trace(value.elements[head], tail);
      case "ObjectExpression":
        return traceObject(context, value, path, exporting, excluded, trace);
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
