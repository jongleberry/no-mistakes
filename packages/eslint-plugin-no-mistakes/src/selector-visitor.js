"use strict";

const {
  attributeName,
  canonicalAttribute,
  isSelectorAttribute,
  literalString,
  options,
  selectorAttributes,
} = require("./helpers");
const { resolveOwnProps } = require("./own-props-spread");
const { unwrapExpression } = require("./rules/async-ast");

function selectorAttributeVisitors(context, callback, reportOpaque) {
  const option = options(context);
  const attrs = selectorAttributes(option);
  const canonical = canonicalAttribute(option);
  return {
    JSXAttribute(node) {
      const name = attributeName(node);
      if (name && isSelectorAttribute(name, attrs)) {
        callback(node, name);
        return;
      }
      if (reportOpaque && namespacedSelector(node, attrs)) {
        reportOpaque(node, { kind: "namespaced" });
      }
    },
    JSXSpreadAttribute(node) {
      if (!reportOpaque) return;
      const shape = spreadSelectorShape(node, attrs, canonical, context);
      if (!shape) return;
      if (shape.kind === "opaque" && !shape.sawSelector && isComponentElement(node.parent)) return;
      reportOpaque(node, shape);
    },
  };
}

function isComponentElement(opening) {
  const name = opening?.name;
  if (name?.type === "JSXMemberExpression") return true;
  return name?.type === "JSXIdentifier" && /^[A-Z]/.test(name.name);
}

function namespacedSelector(attribute, attrs) {
  const name = attribute?.name;
  if (name?.type !== "JSXNamespacedName") return false;
  const local = name.name?.name;
  return typeof local === "string" && attrs.includes(local);
}

function propertyName(prop) {
  if (prop.computed) return literalString(prop.key);
  if (prop.key?.type === "Identifier") return prop.key.name;
  return literalString(prop.key);
}

function spreadSelectorShape(node, attrs, canonical, context) {
  const shape = { opaque: false, sawSelector: false, nonCanonical: false, dynamicValue: false };
  collectSelectorProperties(node.argument, attrs, canonical, shape, context, new Set(), null);
  const { opaque, sawSelector, nonCanonical, dynamicValue } = shape;
  if (opaque) return { kind: "opaque", dynamicValue, sawSelector };
  return sawSelector ? { kind: "selector", nonCanonical, dynamicValue } : null;
}

function collectSelectorProperties(
  expression,
  attrs,
  canonical,
  shape,
  context,
  visited,
  excludedKeys,
) {
  const object = unwrapExpression(expression);
  if (object?.type === "Identifier") {
    const nextVisited = new Set(visited);
    const ownProps = resolveOwnProps(object, context, nextVisited);
    if (ownProps) {
      if (ownProps.defaultExpression) {
        const nextExcluded = excludedKeys
          ? new Set([...excludedKeys, ...ownProps.excludedKeys])
          : ownProps.excludedKeys;
        if (!attrs.every((attr) => nextExcluded.has(attr))) {
          collectSelectorProperties(
            ownProps.defaultExpression,
            attrs,
            canonical,
            shape,
            context,
            nextVisited,
            nextExcluded,
          );
        }
      }
      return;
    }
  }
  if (object?.type !== "ObjectExpression") {
    shape.opaque = true;
    return;
  }
  for (const prop of object.properties) {
    if (prop.type === "SpreadElement") {
      collectSelectorProperties(
        prop.argument,
        attrs,
        canonical,
        shape,
        context,
        visited,
        excludedKeys,
      );
      continue;
    }
    const key = prop.type === "Property" ? propertyName(prop) : null;
    if (!key) {
      shape.opaque = true;
      continue;
    }
    if (excludedKeys?.has(key) || !attrs.includes(key)) continue;
    shape.sawSelector = true;
    if (key !== canonical) shape.nonCanonical = true;
    if (literalString(prop.value) === null) shape.dynamicValue = true;
  }
}

module.exports = {
  selectorAttributeVisitors,
};
