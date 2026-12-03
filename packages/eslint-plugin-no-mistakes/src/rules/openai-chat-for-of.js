"use strict";

const { unwrapExpression, unwrapSequence } = require("./async-ast");
const { resolveVariable, stableVariable } = require("./async-target-bindings");
const { arrayContainer, arraySlot } = require("./openai-chat-array");
const { bindingPattern, elementOrigin } = require("./openai-chat-iterable");
const { isExternalBinding } = require("./openai-chat-origin");
const { MAX_DEPTH, OTHER, SDK, UNKNOWN, merge, other, unknown } = require("./openai-chat-path");
const {
  arrayPropertyBlocked,
  containedArrayWritten,
  propertyBlocked,
} = require("./openai-chat-writes");

const CONCRETE_NON_ARRAY = new Set([
  "Literal",
  "TemplateLiteral",
  "BinaryExpression",
  "UnaryExpression",
  "UpdateExpression",
  "ArrowFunctionExpression",
  "FunctionExpression",
]);

function isNonIterableLiteral(node) {
  if (CONCRETE_NON_ARRAY.has(node.type)) return true;
  if (node.type === "ObjectExpression") {
    return node.properties.every(
      (prop) =>
        prop.type === "Property" &&
        !prop.computed &&
        prop.key.name !== "__proto__" &&
        prop.key.value !== "__proto__",
    );
  }
  return (
    node.type === "ClassExpression" &&
    !node.superClass &&
    node.body.body.every(
      (member) =>
        !member.static ||
        (!member.computed &&
          member.type !== "StaticBlock" &&
          (member.type !== "PropertyDefinition" ||
            !member.value ||
            member.value.type === "Literal")),
    )
  );
}

function isUndefinedSlot(value, context) {
  if (value === null) return true;
  const node = value ? unwrapSequence(unwrapExpression(value)) : null;
  if (!node) return false;
  if (node.type === "UnaryExpression") return node.operator === "void";
  if (node.type !== "Identifier" || node.name !== "undefined") return false;
  const variable = resolveVariable(node, context);
  return !variable?.defs.some((def) => def.type && def.type !== "ImplicitGlobalVariable");
}

function bindingOrigin(values, { context, modules, classify }) {
  let acc = null;
  for (const value of values) {
    if (value === undefined) return unknown();
    const origin = value ? classify(value, context, modules) : other();
    acc = acc ? merge(acc, origin) : origin;
    if (acc.status === UNKNOWN) return acc;
  }
  return acc ?? other();
}

function arrayBlocked(tracks, key, context, shallowOnly = false, minIndex = null) {
  return tracks.some(({ variables, base }) => {
    const slotPath = key == null ? base : base.concat(key);
    const lengthPath = base.concat("length");
    return variables.some(
      (v) =>
        arrayPropertyBlocked(v, slotPath, context, { base, shallowOnly }) ||
        arrayPropertyBlocked(v, lengthPath, context, { base, shallowOnly: true, minIndex }),
    );
  });
}

function isConstructedRow(node, context, depth = 0) {
  if (node?.type === "NewExpression") return true;
  if (node?.type !== "Identifier" || depth >= MAX_DEPTH) return false;
  const init = stableVariable(node, context)?.defs[0].node.init;
  return isConstructedRow(unwrapSequence(unwrapExpression(init)), context, depth + 1);
}

function arrayRow(entry, { context, modules, classify }) {
  const { value, tracks } = entry;
  if (!value)
    return tracks.some(({ variables, base }) =>
      variables.some((variable) => propertyBlocked(variable, base, context)),
    )
      ? undefined
      : value;
  const container = arrayContainer(value, context);
  if (container) {
    if (container.variables.some((variable) => containedArrayWritten(variable, context)))
      return undefined;
    const nextTracks = container.variables.length
      ? tracks.concat({ variables: container.variables, base: [] })
      : tracks;
    if (arrayBlocked(nextTracks, null, context, true)) return undefined;
    return { array: container.array, tracks: nextTracks };
  }
  const node = unwrapSequence(unwrapExpression(value));
  if (
    tracks.some(({ variables, base }) =>
      variables.some((variable) =>
        propertyBlocked(variable, base, context, new Set(), false, true),
      ),
    )
  )
    return undefined;
  if (node.type === "Identifier" && propertyBlocked(resolveVariable(node, context), [], context))
    return undefined;
  const origin = classify(value, context, modules);
  if (origin.status === SDK) return isConstructedRow(node, context) ? null : undefined;
  if (isNonIterableLiteral(node) || (origin.status === OTHER && isExternalBinding(node, context))) {
    return null;
  }
  return undefined;
}

function slotTracks(tracks, key) {
  return tracks.map(({ variables, base }) => ({ variables, base: base.concat(key) }));
}

function collectArrayBindings(pattern, rows, tools, bindings, start = 0) {
  for (const [index, element] of pattern.elements.entries()) {
    const nested = bindingPattern(element?.type === "RestElement" ? element.argument : element);
    if (!nested) continue;
    const offset = start + index;
    if (element.type === "RestElement") {
      if (nested.type === "ArrayPattern")
        collectArrayBindings(nested, rows, tools, bindings, offset);
      else bindings.push({ pattern: nested, ...unknown() });
      continue;
    }
    const key = String(offset);
    if (nested.type === "ArrayPattern") {
      const nextRows = rows.map((row) => {
        if (!row) return row;
        if (arrayBlocked(row.tracks, key, tools.context, true)) return undefined;
        const value = arraySlot(row.array, offset);
        const isDefault =
          element.type === "AssignmentPattern" && isUndefinedSlot(value, tools.context);
        return arrayRow(
          {
            value: isDefault ? element.right : value,
            tracks: isDefault ? [] : slotTracks(row.tracks, key),
          },
          tools,
        );
      });
      collectArrayBindings(nested, nextRows, tools, bindings);
      continue;
    }
    const values = rows.map((row) => {
      if (!row) return row;
      if (arrayBlocked(row.tracks, key, tools.context, false)) return undefined;
      const value = arraySlot(row.array, offset);
      return element.type === "AssignmentPattern" && isUndefinedSlot(value, tools.context)
        ? element.right
        : value;
    });
    const origin = bindingOrigin(values, tools);
    if (origin.status !== OTHER) bindings.push({ pattern: nested, ...origin });
  }
}

function forOfBindings(statement, context, modules, classify) {
  const left = statement.left;
  const pattern = bindingPattern(
    left?.type === "VariableDeclaration" ? left.declarations[0]?.id : left,
  );
  if (!pattern) return [];
  if (pattern.type === "ArrayPattern") {
    const container = arrayContainer(statement.right, context);
    if (container) {
      const tools = { context, modules, classify };
      const rootTracks = container.variables.length
        ? [{ variables: container.variables, base: [] }]
        : [];
      if (arrayBlocked(rootTracks, "length", context, true, container.array.elements.length)) {
        return [{ pattern, ...unknown() }];
      }
      const rows = container.array.elements.map((value, index) =>
        value?.type === "SpreadElement"
          ? undefined
          : arrayRow({ value, tracks: slotTracks(rootTracks, String(index)) }, tools),
      );
      const bindings = [];
      collectArrayBindings(pattern, rows, tools, bindings);
      return bindings;
    }
  }
  const origin = elementOrigin(statement.right, context, modules, new Set(), classify);
  if (origin.status === OTHER) return [];
  if (pattern.type === "ArrayPattern") {
    if (pattern.elements.some((element) => bindingPattern(element)?.type === "ArrayPattern")) {
      return [{ pattern, ...unknown() }];
    }
    // An array pattern on a known client does not read that client.
    if (origin.status !== UNKNOWN) return [];
  }
  return [{ pattern, ...origin }];
}

module.exports = { forOfBindings };
