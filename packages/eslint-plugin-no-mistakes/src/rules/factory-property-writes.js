"use strict";

const { binding, key } = require("./local-policy");
const { definite } = require("./factory-writes");
const { position, compare } = require("./factory-timing");

function reachablePropertyWrite(context, write, variable, returns) {
  const event = position(context, write.left.object, write.range[1], returns);
  if (event.status === "skipped") return null;
  for (
    let scope = event.scope;
    scope && scope !== variable.scope;
    scope = scope.upper?.variableScope
  ) {
    const block = scope.block;
    if (block.type === "FunctionDeclaration" && block.id) {
      const fnVar = binding(context, block.id);
      if (
        fnVar &&
        !fnVar.references.some((ref) => ref.isRead()) &&
        !["ExportNamedDeclaration", "ExportDefaultDeclaration"].includes(block.parent?.type)
      )
        return null;
    } else if (
      ["FunctionExpression", "ArrowFunctionExpression"].includes(block.type) &&
      block.parent?.type === "VariableDeclarator" &&
      block.parent.init === block &&
      block.parent.id.type === "Identifier"
    ) {
      const fnVar = binding(context, block.parent.id);
      if (
        fnVar &&
        !fnVar.references.some((ref) => ref.isRead()) &&
        block.parent.parent?.parent?.type !== "ExportNamedDeclaration"
      )
        return null;
    }
  }
  return event;
}

function collectPropertyWrites(context, variable, id, returns, trace) {
  const readAncestors = context.sourceCode.getAncestors(id);
  const propWrites = [];
  for (const { identifier: refId } of variable.references) {
    const member = refId.parent;
    const write = member.parent;
    if (
      member.type !== "MemberExpression" ||
      member.object !== refId ||
      write.type !== "AssignmentExpression" ||
      write.left !== member
    )
      continue;
    const event = reachablePropertyWrite(context, write, variable, returns);
    if (!event) continue;
    propWrites.push({
      write,
      prop: key(context, member),
      order: event.order,
      definiteWrite:
        write.operator === "=" &&
        event.scope === variable.scope &&
        definite({ writeExpr: write.right }, readAncestors),
    });
  }
  propWrites.sort((a, b) => compare(b.order, a.order));
  const overwritten = new Map();
  for (const item of propWrites) {
    if (item.prop != null && overwritten.has(item.prop)) continue;
    if (trace(item.write.right, [])) return { exposed: true, overwritten };
    if (item.prop != null && item.definiteWrite) overwritten.set(item.prop, item.order);
  }
  return { exposed: false, overwritten };
}

function excludedAfter(context, ref, returns, overwritten, excluded) {
  if (!overwritten.size) return excluded;
  const refOrder = position(context, ref.identifier, ref.writeExpr.range[1], returns).order;
  const hidden = new Set(excluded ?? []);
  for (const [prop, order] of overwritten) {
    if (compare(order, refOrder) > 0) hidden.add(prop);
  }
  return hidden;
}

module.exports = { collectPropertyWrites, excludedAfter };
