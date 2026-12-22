"use strict";

const { unwrapExpression } = require("./async-ast");
const { isDefinitelyUndefinedValue } = require("./imported-call-undefined");
const { literalString, propertyName } = require("./module-mock-helpers");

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

function staticKey(property) {
  if (property.type !== "Property") return null;
  if (property.computed) return literalString(unwrapExpression(property.key));
  return propertyName(property.key);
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

function findVariable(sourceCode, identifier) {
  if (!sourceCode?.getScope) return null;
  let scope = sourceCode.getScope(identifier);
  while (scope) {
    const variable = scope.variables.find((candidate) => candidate.name === identifier.name);
    if (variable) return variable;
    scope = scope.upper;
  }
  return null;
}

function hasLaterWrite(variable) {
  return variable.references.some((reference) => reference.isWrite() && !reference.init);
}

function resolveStaticLiteral(node, sourceCode, seen = new Set()) {
  const current = unwrapExpression(node);
  if (!current) return { known: false };
  if (current.type === "Literal") {
    if (current.regex || typeof current.value === "bigint") return { known: false };
    return { known: true, value: current.value };
  }
  if (current.type === "TemplateLiteral" && current.expressions.length === 0) {
    const cooked = current.quasis[0]?.value?.cooked;
    return cooked == null ? { known: false } : { known: true, value: cooked };
  }
  if (
    current.type === "UnaryExpression" &&
    (current.operator === "+" || current.operator === "-")
  ) {
    const inner = unwrapExpression(current.argument);
    if (inner?.type === "Literal" && typeof inner.value === "number") {
      return { known: true, value: current.operator === "-" ? -inner.value : +inner.value };
    }
    return { known: false };
  }
  if (current.type === "Identifier") {
    const variable = findVariable(sourceCode, current);
    if (!variable || seen.has(variable) || variable.defs.length !== 1) return { known: false };
    const def = variable.defs[0];
    if (
      def.type !== "Variable" ||
      def.parent?.kind !== "const" ||
      def.node?.id?.type !== "Identifier" ||
      !def.node.init ||
      hasLaterWrite(variable)
    ) {
      return { known: false };
    }
    seen.add(variable);
    return resolveStaticLiteral(def.node.init, sourceCode, seen);
  }
  return { known: false };
}

function isForbiddenPropertyPresent(property, sourceCode) {
  if (!property) return false;
  if (property.kind !== "init") return true;
  return !isDefinitelyUndefinedValue(property.value, sourceCode);
}

function findSiblingOptionConflicts(optionsArg, target, sourceCode) {
  if (!target.forbiddenSiblingOptions?.length) return [];
  const rootObject = unwrapExpression(optionsArg);
  if (rootObject?.type !== "ObjectExpression") return [];
  const conflicts = [];
  for (const entry of target.forbiddenSiblingOptions) {
    const targetObject = resolveNestedObject(rootObject, entry.objectPath);
    if (!targetObject) continue;
    const props = effectiveProperties(targetObject);
    const whenProp = props.get(entry.whenProperty);
    if (!whenProp || whenProp.kind !== "init") continue;
    const resolved = resolveStaticLiteral(whenProp.value, sourceCode);
    if (!resolved.known || resolved.value !== entry.whenValue) continue;
    const forbidProp = props.get(entry.forbidProperty);
    if (!isForbiddenPropertyPresent(forbidProp, sourceCode)) continue;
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
