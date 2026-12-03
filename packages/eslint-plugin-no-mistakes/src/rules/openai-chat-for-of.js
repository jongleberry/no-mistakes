"use strict";

const { unwrapExpression, unwrapSequence } = require("./async-ast");
const { arrayContainer, arraySlot } = require("./openai-chat-array");
const { bindingPattern, elementOrigin } = require("./openai-chat-iterable");
const { isExternalBinding } = require("./openai-chat-origin");
const { OTHER, SDK, UNKNOWN, merge, other, unknown } = require("./openai-chat-path");
const { propertyBlocked } = require("./openai-chat-writes");

const CONCRETE_NON_ARRAY = new Set([
  "ObjectExpression",
  "Literal",
  "TemplateLiteral",
  "BinaryExpression",
  "UnaryExpression",
  "UpdateExpression",
  "ArrowFunctionExpression",
  "FunctionExpression",
  "ClassExpression",
]);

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

function arrayBlocked(tracks, key, context, shallowOnly = false) {
  return tracks.some(({ variables, base }) => {
    const slotPath = key == null ? base : base.concat(key);
    const lengthPath = base.concat("length");
    return variables.some(
      (v) =>
        propertyBlocked(v, slotPath, context, new Set(), false, shallowOnly) ||
        propertyBlocked(v, lengthPath, context, new Set(), false, true),
    );
  });
}

function arrayRow(entry, { context, modules, classify }) {
  const { value, tracks } = entry;
  if (arrayBlocked(tracks, null, context, true)) return undefined;
  if (!value) return value;
  const container = arrayContainer(value, context);
  if (container) {
    const nextTracks = container.variables.length
      ? tracks.concat({ variables: container.variables, base: [] })
      : tracks;
    if (arrayBlocked(nextTracks, "length", context, true)) return undefined;
    return { array: container.array, tracks: nextTracks };
  }
  const node = unwrapSequence(unwrapExpression(value));
  const origin = classify(value, context, modules);
  if (origin.status === SDK) return null;
  if (
    CONCRETE_NON_ARRAY.has(node.type) ||
    (origin.status === OTHER && isExternalBinding(node, context))
  ) {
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
      continue;
    }
    const key = String(offset);
    if (nested.type === "ArrayPattern") {
      const nextRows = rows.map((row) => {
        if (!row) return row;
        if (arrayBlocked(row.tracks, key, tools.context, true)) return undefined;
        const value = arraySlot(row.array, offset);
        const isDefault = value === null && element.type === "AssignmentPattern";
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
      return value === null && element.type === "AssignmentPattern" ? element.right : value;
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
      if (arrayBlocked(rootTracks, "length", context, true)) {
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
    if (pattern.elements.some((element) => bindingPattern(element)?.type === "ArrayPattern")) {
      return [{ pattern, ...unknown() }];
    }
  }
  const origin = elementOrigin(statement.right, context, modules, new Set(), classify);
  if (origin.status === OTHER) return [];
  // An array pattern on a known client does not read that client.
  if (pattern.type === "ArrayPattern" && origin.status !== UNKNOWN) return [];
  return [{ pattern, ...origin }];
}

module.exports = { forOfBindings };
