"use strict";

const { unwrapExpression, unwrapSequence } = require("./async-ast");
const { isReassigned, resolveVariable } = require("./async-target-bindings");
const { classStaticMember } = require("./openai-chat-class");
const { arrayExpression, bindingPattern, patternSegment } = require("./openai-chat-iterable");
const { lookup, objectExpression } = require("./openai-chat-object");

const DEFINED_TYPES = new Set([
  "ArrayExpression",
  "ArrowFunctionExpression",
  "BinaryExpression",
  "ClassExpression",
  "FunctionExpression",
  "Literal",
  "NewExpression",
  "ObjectExpression",
  "TemplateLiteral",
  "UpdateExpression",
]);

function isDefinedValue(node, context, seen = new Set()) {
  node = unwrapSequence(unwrapExpression(node));
  if (!node || seen.has(node)) return false;
  if (DEFINED_TYPES.has(node.type)) return true;
  if (node.type === "UnaryExpression") return node.operator !== "void";
  if (node.type !== "Identifier") return false;
  const variable = resolveVariable(node, context);
  if (!variable || variable.defs.length !== 1 || isReassigned(node, context)) return false;
  const def = variable.defs[0];
  if (def.type !== "Variable" || def.node?.id?.type !== "Identifier") return false;
  return isDefinedValue(def.node.init, context, new Set(seen).add(node));
}

function arrayElementNode(source, index, context) {
  const array = arrayExpression(source, context, new Set());
  if (!array || index >= array.elements.length) return null;
  for (let i = 0; i <= index; i += 1) {
    if (array.elements[i]?.type === "SpreadElement") return null;
  }
  return array.elements[index] || null;
}

function arrayRestSource(source, index, context) {
  const array = arrayExpression(source, context, new Set());
  if (!array) return null;
  for (let i = 0; i < index && i < array.elements.length; i += 1) {
    if (array.elements[i]?.type === "SpreadElement") return null;
  }
  return { type: "ArrayExpression", elements: array.elements.slice(index) };
}

function propertyValue(root, name, tools) {
  if (!root || typeof name !== "string") return null;
  const found = objectExpression(root, tools.context, new Set());
  if (found) {
    const value = lookup(found, name, tools.context, new Set());
    if (value === undefined) return "unresolved";
    if (!value) return "missing";
    return value;
  }
  const foundStatic = classStaticMember(
    root,
    name,
    tools.context,
    tools.modules,
    new Set(),
    tools.classify,
  );
  if (!foundStatic) return null;
  if (foundStatic.state === "unknown") return "unresolved";
  return foundStatic.state === "value" ? foundStatic.node : "missing";
}

function markDefinedDefaults(pattern, source, tools, skippedDefaults) {
  if (!pattern || !source) return;
  if (pattern.type === "ArrayPattern") {
    for (let index = 0; index < pattern.elements.length; index += 1) {
      const element = pattern.elements[index];
      if (!element) continue;
      if (element.type === "RestElement") {
        if (element.argument.type === "ArrayPattern") {
          markDefinedDefaults(
            element.argument,
            arrayRestSource(source, index, tools.context),
            tools,
            skippedDefaults,
          );
        }
        continue;
      }
      const value = arrayElementNode(source, index, tools.context);
      if (!value || !isDefinedValue(value, tools.context)) continue;
      if (element.type === "AssignmentPattern") skippedDefaults.add(element);
      markDefinedDefaults(bindingPattern(element), value, tools, skippedDefaults);
    }
    return;
  }
  for (const prop of pattern.properties) {
    if (prop.type === "RestElement") continue;
    const name = patternSegment(prop, tools.context);
    if (name === undefined) continue;
    const value = propertyValue(source, name, tools);
    if (typeof value !== "object" || !value || !isDefinedValue(value, tools.context)) continue;
    if (prop.value.type === "AssignmentPattern") skippedDefaults.add(prop.value);
    markDefinedDefaults(bindingPattern(prop.value), value, tools, skippedDefaults);
  }
}

function markForOfDefaults(binding, right, tools, skippedDefaults) {
  let sources = [right];
  for (let step = 0; step <= (binding.peel ?? 0); step += 1) {
    const next = [];
    for (const source of sources) {
      const array = arrayExpression(source, tools.context, new Set());
      if (!array || array.elements.length === 0) return;
      for (const element of array.elements) {
        if (!element || element.type === "SpreadElement") return;
        next.push(element);
      }
    }
    sources = next;
  }
  let common = null;
  for (const element of sources) {
    const elementSkipped = new Set();
    markDefinedDefaults(binding.pattern, element, tools, elementSkipped);
    if (common == null) common = elementSkipped;
    else for (const node of common) if (!elementSkipped.has(node)) common.delete(node);
    if (common.size === 0) return;
  }
  for (const node of common) skippedDefaults.add(node);
}

module.exports = { isDefinedValue, markDefinedDefaults, markForOfDefaults, propertyValue };
