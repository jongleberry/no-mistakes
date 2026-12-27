"use strict";

const { unwrapExpression } = require("./async-ast");
const {
  isForbiddenPropertyPresent,
  resolveStaticLiteral,
  staticKey,
} = require("./sibling-option-properties");

const MAX_OBJECT_PATH_SEGMENTS = 16;

const forbiddenSiblingOptionsSchema = {
  type: "array",
  minItems: 1,
  items: {
    type: "object",
    additionalProperties: false,
    required: ["whenProperty", "whenValue", "forbidProperty"],
    properties: {
      objectPath: {
        anyOf: [
          { type: "string", minLength: 1, maxLength: 256 },
          {
            type: "array",
            minItems: 1,
            maxItems: MAX_OBJECT_PATH_SEGMENTS,
            items: { type: "string", minLength: 1, maxLength: 128 },
          },
        ],
      },
      whenProperty: { type: "string", minLength: 1 },
      whenValue: { type: ["string", "number", "boolean", "null"] },
      forbidProperty: { type: "string", minLength: 1 },
      message: { type: "string", minLength: 1 },
    },
  },
};

function normalizeObjectPath(rawPath) {
  if (rawPath === undefined) return [];
  const parts = Array.isArray(rawPath) ? rawPath.slice() : String(rawPath).split(".");
  const shown = Array.isArray(rawPath) ? rawPath.join(".") : String(rawPath);
  const empty = parts.findIndex((part) => part === "");
  if (empty !== -1) {
    throw new Error(`Invalid objectPath '${shown}': empty segment at index ${empty}`);
  }
  if (parts.length > MAX_OBJECT_PATH_SEGMENTS) {
    throw new Error(
      `Invalid objectPath '${shown}': has ${parts.length} segments; the maximum is ${MAX_OBJECT_PATH_SEGMENTS}`,
    );
  }
  return parts;
}

function compileForbiddenSiblingOptions(entries) {
  if (entries === undefined) return undefined;
  if (!Array.isArray(entries)) return undefined;
  const compiled = [];
  for (const entry of entries) {
    if (entry.whenProperty === entry.forbidProperty) {
      throw new Error(
        `Invalid forbiddenSiblingOptions entry: whenProperty and forbidProperty must name different sibling properties ('${entry.whenProperty}')`,
      );
    }
    const next = {
      objectPath: normalizeObjectPath(entry.objectPath),
      whenProperty: entry.whenProperty,
      whenValue: entry.whenValue,
      forbidProperty: entry.forbidProperty,
    };
    if (typeof entry.message === "string" && entry.message) next.message = entry.message;
    compiled.push(next);
  }
  return compiled.length > 0 ? compiled : undefined;
}

// Left-to-right walk. A later spread or dynamic computed key clears earlier
// entries because it could overwrite them; keys written after it remain proven.
function effectiveProperties(objectExpr) {
  const values = new Map();
  if (objectExpr?.type !== "ObjectExpression") return values;
  for (const property of objectExpr.properties) {
    if (property.type === "SpreadElement") {
      values.clear();
      continue;
    }
    const name = staticKey(property);
    if (name == null) {
      values.clear();
      continue;
    }
    values.set(name, property);
  }
  return values;
}

function resolveNestedObject(rootObject, objectPath) {
  let current = rootObject;
  for (const segment of objectPath) {
    const property = effectiveProperties(current).get(segment);
    if (!property || property.kind !== "init") return null;
    const next = unwrapExpression(property.value);
    if (next?.type !== "ObjectExpression") return null;
    current = next;
  }
  return current;
}

function matchesWhen(property, entry, sourceCode) {
  if (property?.kind !== "init") return false;
  const resolved = resolveStaticLiteral(property.value, sourceCode);
  return resolved.known && resolved.value === entry.whenValue;
}

// Each possible object has just two relevant facts. Keep at most four states
// even across many spreads, without combining mutually exclusive spread arms.
const TRIGGER = 1;
const FORBIDDEN = 2;

function objectStates(expression, states, entry, sourceCode) {
  const node = unwrapExpression(expression);
  if (node.type === "ConditionalExpression") {
    return new Set([
      ...objectStates(node.consequent, states, entry, sourceCode),
      ...objectStates(node.alternate, states, entry, sourceCode),
    ]);
  }
  if (node.type === "LogicalExpression" && node.operator === "&&") {
    return new Set([...states, ...objectStates(node.right, states, entry, sourceCode)]);
  }
  if (node.type !== "ObjectExpression") return new Set([0]);
  for (const property of node.properties) {
    if (property.type === "SpreadElement") {
      states = objectStates(property.argument, states, entry, sourceCode);
      continue;
    }
    const key = staticKey(property);
    if (key == null) states = new Set([0]);
    else if (key === entry.whenProperty) {
      const matches =
        property.kind === "init" && possibleTrigger(property.value, entry, sourceCode);
      states = new Set([...states].map((state) => (state & FORBIDDEN) | (matches ? TRIGGER : 0)));
    } else if (key === entry.forbidProperty) {
      const present = isForbiddenPropertyPresent(property, sourceCode);
      states = new Set([...states].map((state) => (state & TRIGGER) | (present ? FORBIDDEN : 0)));
    }
  }
  return states;
}

function possibleTrigger(value, entry, sourceCode) {
  const node = unwrapExpression(value);
  if (node.type === "ConditionalExpression") {
    return (
      possibleTrigger(node.consequent, entry, sourceCode) ||
      possibleTrigger(node.alternate, entry, sourceCode)
    );
  }
  const resolved = resolveStaticLiteral(node, sourceCode);
  return resolved.known && resolved.value === entry.whenValue;
}

function hasConflict(object, entry, sourceCode, standalone) {
  if (standalone) {
    return objectStates(object, new Set([0]), entry, sourceCode).has(TRIGGER | FORBIDDEN);
  }
  const props = effectiveProperties(object);
  return (
    matchesWhen(props.get(entry.whenProperty), entry, sourceCode) &&
    isForbiddenPropertyPresent(props.get(entry.forbidProperty), sourceCode)
  );
}

function findSiblingOptionConflicts(optionsArg, target, sourceCode) {
  if (!target.forbiddenSiblingOptions?.length) return [];
  const rootObject = unwrapExpression(optionsArg);
  if (rootObject?.type !== "ObjectExpression") return [];
  const conflicts = [];
  for (const entry of target.forbiddenSiblingOptions) {
    const targetObject = resolveNestedObject(rootObject, entry.objectPath);
    if (!targetObject) continue;
    if (!hasConflict(targetObject, entry, sourceCode, target.optionsPosition === undefined))
      continue;
    const prefix = entry.objectPath.length > 0 ? `${entry.objectPath.join(".")}.` : "";
    conflicts.push({
      entry,
      optionPath: `${prefix}${entry.forbidProperty}`,
      whenPath: `${prefix}${entry.whenProperty}`,
      whenValue: JSON.stringify(entry.whenValue),
    });
  }
  return conflicts;
}

module.exports = {
  compileForbiddenSiblingOptions,
  findSiblingOptionConflicts,
  forbiddenSiblingOptionsSchema,
};
