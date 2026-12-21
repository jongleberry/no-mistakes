"use strict";

const {
  policy,
  staticValue,
  list,
  text,
  object,
  inFile,
  binding,
  constant,
  key,
  imported,
  unwrap,
} = require("./local-policy");

const exception = object(
  {
    file: text,
    member: text,
    source: text,
    imported: text,
    option: text,
    local: text,
    constant: text,
    value: { type: ["string", "number", "boolean", "null"] },
  },
  ["file", "member", "source", "imported", "value"],
);

function literal(context, node, rule) {
  if (rule.constant) {
    const id = unwrap(node);
    if (id.type !== "Identifier" || id.name !== rule.constant) return false;
    const variable = binding(context, id);
    if (variable?.scope.block.type !== "Program" || variable.defs.length !== 1) return false;
  }
  return staticValue(constant(context, node)) === rule.value;
}

// A const binding does not freeze its object. Reject previous escapes and
// mutations. Spreading into another literal copies the option by value.
function stableOptions(context, node) {
  const id = unwrap(node);
  if (id.type !== "Identifier") return true;
  return binding(context, id).references.every((ref) => {
    if (ref.init || ref.identifier.range[0] >= id.range[0]) return true;
    let parent = ref.identifier.parent;
    while (unwrap(parent) === ref.identifier) parent = parent.parent;
    if (parent.type === "TSTypeQuery" || ref.isValueReference === false) return true;
    return parent.type === "SpreadElement" && parent.parent.type === "ObjectExpression";
  });
}

// A constructor can copy the options, invoking getters before reading the
// guarded key. Only a single literal return proves an inline getter inert.
function inertGetter(prop) {
  const body = prop.value.body.body;
  return (
    body.length === 1 && body[0].type === "ReturnStatement" && body[0].argument?.type === "Literal"
  );
}

// Only a definitely absent key lets an earlier property survive a spread.
function effective(context, node, rule, seen) {
  const obj = constant(context, node);
  if (obj?.type !== "ObjectExpression" || seen.has(obj) || !stableOptions(context, node))
    return false;
  // Spreading an accessor can change later properties through this.
  if (
    obj.properties.some(
      (prop) =>
        prop.kind === "get" &&
        (seen.size || unwrap(node).type === "Identifier" || !inertGetter(prop)),
    )
  )
    return false;
  seen.add(obj);
  for (let i = obj.properties.length - 1; i >= 0; i--) {
    const prop = obj.properties[i];
    if (prop.type === "SpreadElement") {
      const result = effective(context, prop.argument, rule, seen);
      if (result !== undefined) return result;
    } else {
      const name = key(context, prop);
      if (name == null) return false;
      if (name === rule.option) return prop.kind === "init" && literal(context, prop.value, rule);
    }
  }
  seen.delete(obj);
  return undefined;
}

function allowed(context, node, rule) {
  const call = node.parent;
  if (node.optional || call.type !== "CallExpression" || call.optional || call.callee !== node)
    return false;
  let receiver = unwrap(node.object);
  if (rule.option) {
    if (receiver.type !== "Identifier" || call.arguments.length) return false;
    const init = constant(context, receiver);
    if (
      init?.type !== "NewExpression" ||
      init.arguments.length !== 1 ||
      !effective(context, init.arguments[0], rule, new Set())
    )
      return false;
    receiver = unwrap(init.callee);
  } else if (call.arguments.length !== 1 || !literal(context, call.arguments[0], rule))
    return false;
  if (receiver.type !== "Identifier") return false;
  if (rule.local && receiver.name !== rule.local) return false;
  const defs = binding(context, receiver)?.defs;
  const origin = defs?.length === 1 && imported(defs[0]);
  return origin?.source === rule.source && origin.name === rule.imported;
}

function readKey(context, node) {
  const property = unwrap(node.property ?? node.key);
  if (node.computed && property.type === "TemplateLiteral") return staticValue(property);
  return key(context, node);
}

function writeOnly(node) {
  let target = node;
  while (
    unwrap(target.parent) === target ||
    target.parent.type === "ArrayPattern" ||
    (target.parent.type === "Property" &&
      target.parent.parent.type === "ObjectPattern" &&
      target.parent.value === target) ||
    target.parent.type === "ObjectPattern" ||
    (target.parent.type === "AssignmentPattern" && target.parent.left === target)
  )
    target = target.parent;
  const parent = target.parent;
  return (
    (parent.type === "AssignmentExpression" && parent.operator === "=" && parent.left === target) ||
    (parent.type === "UnaryExpression" && parent.operator === "delete") ||
    ((parent.type === "ForOfStatement" || parent.type === "ForInStatement") &&
      parent.left === target)
  );
}

module.exports = policy(
  "restricted-member-reads",
  "Replace the member without reading its live value.",
  { members: list(text), allowCalls: list(exception) },
  ["members"],
  (context, options, report) => {
    const exceptions = (options.allowCalls ?? []).filter((rule) => inFile(context, rule.file));
    return {
      MemberExpression(node) {
        const name = readKey(context, node);
        if (!options.members.includes(name) || writeOnly(node)) return;
        if (!exceptions.some((rule) => rule.member === name && allowed(context, node, rule)))
          report(node);
      },
      Property(node) {
        if (
          node.parent.type === "ObjectPattern" &&
          options.members.includes(readKey(context, node))
        )
          report(node);
      },
    };
  },
);
