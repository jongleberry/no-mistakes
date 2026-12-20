"use strict";

const { unwrapExpression } = require("./async-ast");
const { memberName } = require("./test-message-expect");
const { resolveVariable } = require("./test-no-shared-state-aliases");

function immutableConstDef(identifier, context, allowLet = false) {
  const variable = resolveVariable(identifier, context);
  if (variable?.defs.length !== 1) return null;
  const [def] = variable.defs;
  if (
    def.type !== "Variable" ||
    (def.parent.kind !== "const" && !(allowLet && def.parent.kind === "let")) ||
    !def.node.init ||
    def.node.init.range[1] > identifier.range[0] ||
    variable.references.some((ref) => ref.isWrite() && !ref.init)
  ) {
    return null;
  }
  return def.node;
}

// A computed key is stable when it is a declared const bound to a value, so both reads agree.
function stableKeyBinding(property, context) {
  const key = unwrapExpression(property);
  if (key?.type !== "Identifier") return null;
  return immutableConstDef(key, context)?.id.type === "Identifier"
    ? resolveVariable(key, context)
    : null;
}

function canonicalPath(node, context, { stableKeys = false } = {}) {
  const current = unwrapExpression(node);
  if (current.type === "Identifier") {
    return { rootVar: resolveVariable(current, context), rootName: current.name, segments: [] };
  }
  if (current.type === "ThisExpression") {
    return { rootVar: null, rootName: "this", segments: [] };
  }
  if (
    current.type !== "MemberExpression" ||
    unwrapExpression(current.property)?.type === "SequenceExpression"
  ) {
    return null;
  }
  const segment =
    memberName(current) ??
    (stableKeys && current.computed ? stableKeyBinding(current.property, context) : null);
  if (segment === null) return null;
  const base = canonicalPath(current.object, context, { stableKeys });
  return base ? { ...base, segments: [...base.segments, segment] } : null;
}

function samePath(left, right) {
  if (!left || !right || left.segments.length !== right.segments.length) return false;
  if (left.rootVar || right.rootVar) {
    if (left.rootVar !== right.rootVar) return false;
  } else if (left.rootName !== right.rootName) {
    return false;
  }
  return left.segments.every((segment, index) => segment === right.segments[index]);
}

const COMPARISON_OPERATORS = new Set(["===", "!==", "==", "!=", "<", "<=", ">", ">="]);

// A comparison of paths and literals reads state but cannot change it.
function canonicalValue(node, context) {
  const current = unwrapExpression(node);
  if (current.type === "Literal" && !current.regex) return { literal: current.value };
  if (current.type === "TemplateLiteral" && current.expressions.length === 0)
    return { literal: current.quasis[0].value.cooked };
  if (current.type === "UnaryExpression" && ["+", "-"].includes(current.operator)) {
    const arg = unwrapExpression(current.argument);
    if (arg.type !== "Literal") return null;
    if (typeof arg.value === "number")
      return { literal: current.operator === "-" ? -arg.value : arg.value };
    if (typeof arg.value === "bigint" && current.operator === "-") return { literal: -arg.value };
  }
  if (current.type === "BinaryExpression" && COMPARISON_OPERATORS.has(current.operator)) {
    const left = canonicalValue(current.left, context);
    const right = canonicalValue(current.right, context);
    return left && right ? { operator: current.operator, left, right } : null;
  }
  const path = canonicalPath(current, context, { stableKeys: true });
  return path ? { path } : null;
}

function sameValue(left, right) {
  if (!left || !right) return false;
  if (left.operator || right.operator) {
    return (
      left.operator === right.operator &&
      sameValue(left.left, right.left) &&
      sameValue(left.right, right.right)
    );
  }
  if ("literal" in left || "literal" in right) {
    return "literal" in left && "literal" in right && Object.is(left.literal, right.literal);
  }
  return samePath(left.path, right.path);
}

module.exports = { canonicalPath, canonicalValue, immutableConstDef, samePath, sameValue };
