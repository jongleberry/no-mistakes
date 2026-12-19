"use strict";

const { key, unwrap } = require("./local-policy");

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

// Scope managers can expose both the source and default as writes. The
// default belongs to the binding itself, without the source projection.
function defaultValue(context, ref) {
  const pattern = ref.identifier.parent;
  if (pattern.type !== "AssignmentPattern") return;
  const input = unwrap(ref.writeExpr);
  const field = pattern.parent;
  if (input.type === "ObjectExpression" && field.type === "Property") {
    const name = key(context, field);
    const last = input.properties.findLast(
      (prop) => prop.type === "SpreadElement" || key(context, prop) === name,
    );
    if (last?.type === "Property" && unwrap(last.value).type === "Literal") return;
  }
  return pattern.right;
}

module.exports = { projection, moduleMatch, guardLiteral, defaultValue };
