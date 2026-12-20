"use strict";

const { binding, key, unwrap } = require("./local-policy");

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

function restExcluded(context, id, excluded) {
  const rest = id.parent;
  if (rest?.type !== "RestElement" || rest.argument !== id) return excluded;
  const pattern = rest.parent;
  if (pattern?.type !== "ObjectPattern") return excluded;
  const keys = new Set(excluded);
  for (const prop of pattern.properties) {
    if (prop.type !== "Property") continue;
    const name = key(context, prop);
    if (name != null) keys.add(name);
  }
  return keys;
}

function moduleMatch(target, source, name, path, exporting, excluded) {
  if (source !== target.source) return false;
  if (name === "*" || (name === "default" && path.length)) {
    if (!path.length) return exporting && target.factories.some((name) => !excluded?.has(name));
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
  let supplied;
  if (input.type === "ArrayExpression" && field.type === "ArrayPattern") {
    const index = field.elements.indexOf(pattern);
    if (!input.elements.slice(0, index).some((item) => item?.type === "SpreadElement"))
      supplied = input.elements[index];
  }
  if (input.type === "ObjectExpression" && field.type === "Property") {
    const name = key(context, field);
    const last = input.properties.findLast(
      (prop) => prop.type === "SpreadElement" || key(context, prop) === name,
    );
    if (name != null && last?.type === "Property") supplied = last.value;
  }
  if (
    [
      "Literal",
      "FunctionExpression",
      "ArrowFunctionExpression",
      "ClassExpression",
      "ObjectExpression",
      "ArrayExpression",
      "NewExpression",
      "TemplateLiteral",
    ].includes(unwrap(supplied)?.type)
  )
    return;
  return pattern.right;
}

// Only literal objects and direct const aliases prove a spread supplies a key.
// A conditional source may omit it, so keep earlier candidates in that case.
function collectSpreadKeys(context, source, hidden, seen) {
  const value = unwrap(source);
  if (!value || seen.has(value) || seen.size >= 512) return;
  seen.add(value);
  if (value.type === "Identifier") {
    const defs = binding(context, value)?.defs;
    const def = defs?.length === 1 ? defs[0] : null;
    if (def?.parent?.kind === "const" && def.node.id.type === "Identifier")
      collectSpreadKeys(context, def.node.init, hidden, seen);
  } else if (value.type === "ObjectExpression") {
    for (const prop of value.properties) {
      if (prop.type === "SpreadElement") collectSpreadKeys(context, prop.argument, hidden, seen);
      else {
        const name = key(context, prop);
        if (name != null) hidden.add(name);
      }
    }
  }
}

function traceObject(context, value, path, exporting, excluded, trace) {
  const [head, ...tail] = path;
  // A spread contributes only keys not replaced to its right.
  const whole = exporting && !path.length;
  const hidden = new Set(excluded);
  const seen = new Set();
  for (let i = value.properties.length - 1; i >= 0; i--) {
    const prop = value.properties[i];
    if (prop.type === "SpreadElement") {
      if (trace(prop.argument, path, hidden)) return true;
      const supplied = whole ? hidden : new Set();
      collectSpreadKeys(context, prop.argument, supplied, seen);
      if (!whole && supplied.has(head)) return false;
      continue;
    }
    const name = key(context, prop);
    if (!whole) {
      if (head != null && name === head) return trace(prop.value, tail);
    } else if (!hidden.has(name)) {
      if (trace(prop.value, tail, null)) return true;
      if (name != null) hidden.add(name);
    }
  }
  return false;
}

module.exports = { traceObject, projection, moduleMatch, guardLiteral, defaultValue, restExcluded };
