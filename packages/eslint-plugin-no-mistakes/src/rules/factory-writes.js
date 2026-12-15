"use strict";

function immediate(fn) {
  return (
    fn.parent?.type === "CallExpression" && fn.parent.callee === fn && !fn.generator && !fn.async
  );
}

// Sort body events after the arguments but before the call returns. Preserve
// source order inside each invocation, including nested immediate functions.
function position(context, node, offset) {
  const order = [offset];
  let scope = context.sourceCode.getScope(node).variableScope;
  while (immediate(scope.block)) {
    order.unshift(scope.block.parent.range[1] - 0.5);
    scope = scope.upper.variableScope;
  }
  return { order, scope };
}

function compare(a, b) {
  for (let i = 0; i < Math.min(a.length, b.length); i++) {
    if (a[i] !== b[i]) return a[i] - b[i];
  }
  return a.length - b.length;
}

function visible(scope, owner) {
  for (let current = scope; current; current = current.upper) {
    if (current === owner) return true;
  }
  return false;
}

// A straight-line write replaces earlier candidates. Stop at conditional
// boundaries, including an invocation that is itself conditional.
function definite(ref, ancestors) {
  let current = ref.writeExpr.parent;
  if (current.type === "VariableDeclarator") current = current.parent;
  else if (current.type !== "AssignmentExpression" || current.operator !== "=") return false;
  while (current.parent) {
    const parent = current.parent;
    if (parent.type === "Program" || parent.type === "BlockStatement") {
      if (ancestors.includes(parent)) return true;
      if (!immediate(parent.parent)) return false;
      current = parent.parent.parent;
    } else if (parent.type === "ArrowFunctionExpression" && immediate(parent)) {
      current = parent.parent;
    } else if (
      parent.type === "ExpressionStatement" ||
      parent.type === "ExportNamedDeclaration" ||
      parent.type === "SequenceExpression" ||
      (parent.type === "CallExpression" && !parent.optional)
    ) {
      current = parent;
    } else return false;
  }
  return false;
}

function* reachingWrites(context, variable, id, cache) {
  if (!cache.has(variable)) {
    const entries = variable.references
      .filter((ref) => ref.writeExpr)
      .map((ref) => ({
        ref,
        ...position(context, ref.identifier, ref.writeExpr.range[1]),
      }));
    cache.set(
      variable,
      entries.sort((a, b) => compare(b.order, a.order)),
    );
  }
  const entries = cache.get(variable);
  if (!entries.length) return;
  const use = position(context, id, id.range[0]);
  for (const { ref, order, scope } of entries) {
    if (compare(order, use.order) > 0 || !visible(use.scope, scope)) continue;
    yield ref;
    if (definite(ref, context.sourceCode.getAncestors(id))) return;
  }
}

module.exports = { reachingWrites };
