"use strict";

const { unwrapExpression, unwrapSequence } = require("./async-ast");
const { arrayContainer, arraySlot } = require("./openai-chat-array");
const { isUndefinedSlot, markSlotDefault } = require("./openai-chat-default-presence");
const { bindingPattern, iterableWritten, loopElementOrigin } = require("./openai-chat-iterable");
const {
  collectObjectBinding,
  isNonIterableLiteral,
  objectSelections,
} = require("./openai-chat-loop-object");
const {
  isConstructedRow,
  objectArrayPaths,
  objectReadPaths,
  selectedValueWritten,
} = require("./openai-chat-match");
const { isExternalBinding } = require("./openai-chat-external-binding");
const { MAX_DEPTH, OTHER, SDK, UNKNOWN, unknown } = require("./openai-chat-path");
const { walkPattern } = require("./openai-chat-pattern");
const { arrayPropertyBlocked, propertyBlocked } = require("./openai-chat-writes");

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
    const nextTracks = container.variables.length
      ? tracks.concat({ variables: container.variables, base: [] })
      : tracks;
    if (arrayBlocked(nextTracks, null, context, true)) return undefined;
    return { array: container.array, tracks: nextTracks };
  }
  const node = unwrapSequence(unwrapExpression(value));
  if (node.type === "Literal" && node.value === "") {
    return { array: { elements: [] }, tracks };
  }
  if (
    tracks.some(({ variables, base }) =>
      variables.some((variable) =>
        propertyBlocked(variable, base, context, new Set(), false, "iterator"),
      ),
    )
  )
    return undefined;
  if (
    (node.type === "Identifier" || node.type === "MemberExpression") &&
    iterableWritten(node, context)
  )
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
    const valueAt = (row) =>
      row && !arrayBlocked(row.tracks, key, tools.context, true)
        ? arraySlot(row.array, offset)
        : undefined;
    markSlotDefault(element, rows, valueAt, tools);
    if (nested.type === "ArrayPattern") {
      const nextRows = rows.map((row) => {
        if (!row) return row;
        const value = valueAt(row);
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
    for (const selection of objectSelections(nested, tools)) {
      const paths = objectReadPaths(selection, tools);
      const arrayPaths = objectArrayPaths(selection, tools.context);
      const rowPaths = paths.map((path) => [key, ...path]);
      const values = rows.map((row) => {
        if (!row) return row;
        if (rowPaths.some((path) => arrayBlocked(row.tracks, path, tools.context)))
          return undefined;
        const value = valueAt(row);
        const selected =
          element.type === "AssignmentPattern" && isUndefinedSlot(value, tools.context)
            ? element.right
            : value;
        return selectedValueWritten(selected, paths, tools.context, 0, arrayPaths)
          ? undefined
          : selected;
      });
      collectObjectBinding(selection, values, tools, bindings);
    }
  }
}

function forOfBindings(statement, tools, depth = 0) {
  const { context, modules, classify } = tools;
  const left = statement.left;
  const pattern = bindingPattern(
    left?.type === "VariableDeclaration" ? left.declarations[0]?.id : left,
  );
  if (!pattern) return [];
  if (pattern.type === "ArrayPattern") {
    const container = arrayContainer(statement.right, context);
    if (container) {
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
    const source = unwrapSequence(unwrapExpression(statement.right));
    if (source?.type === "ConditionalExpression" && depth >= MAX_DEPTH)
      return [{ pattern, ...unknown() }];
    if (source?.type === "ConditionalExpression") {
      let emitted = false;
      const probe = {
        ...tools,
        defaultStates: new WeakMap(),
        emit: () => {
          emitted = true;
        },
      };
      const choices = [source.consequent, source.alternate].map((right) =>
        forOfBindings({ ...statement, right }, probe, depth + 1),
      );
      for (const choice of choices) {
        for (const binding of choice) {
          walkPattern(binding.pattern, binding.segments, binding.status, binding.source, {
            ...probe,
            selectedPathsChecked: binding.selectedPathsChecked,
          });
        }
      }
      if (emitted) return [{ pattern, ...unknown() }];
      return [];
    }
  }
  const origin = loopElementOrigin(statement.right, context, modules, classify);
  if (pattern.type !== "ArrayPattern")
    return origin.status === OTHER ? [] : [{ pattern, ...origin }];
  const nested = pattern.elements.some(
    (element) => bindingPattern(element)?.type === "ArrayPattern",
  );
  if (origin.status !== OTHER) {
    if (nested) return [{ pattern, ...unknown() }];
    return origin.status === UNKNOWN ? [{ pattern, ...origin }] : [];
  }
  return iterableWritten(statement.right, context, {
    includeNestedRows: true,
    skipRootReorder: true,
  })
    ? [{ pattern, ...unknown() }]
    : [];
}

module.exports = { forOfBindings };
