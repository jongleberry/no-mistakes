"use strict";

const { attributeName, selectorLiteral } = require("../helpers");
const { isFunction, isTransparentExpression, unwrapExpression } = require("./async-ast");

const names = { type: "array", items: { type: "string", minLength: 1 }, uniqueItems: true };

function tag(element) {
  let node = element.openingElement.name;
  const parts = [];
  while (node.type === "JSXMemberExpression") {
    parts.unshift(node.property.name);
    node = node.object;
  }
  return [node.name, ...parts].join(".");
}

function prop(element, key) {
  return element.openingElement.attributes.find((attr) => attributeName(attr) === key);
}

function spread(element) {
  return element.openingElement.attributes.some((attr) => attr.type === "JSXSpreadAttribute");
}

function literal(element, key) {
  const attr = prop(element, key);
  return attr ? selectorLiteral(attr) : undefined;
}

// A child expression can wrap a result in a call, array or other expression.
// Stop at JSX props and separately defined functions, which may render elsewhere.
function resultWrapper(node) {
  if (isFunction(node)) {
    let parent = node.parent;
    while (isTransparentExpression(parent)) parent = parent.parent;
    return parent?.type === "CallExpression";
  }
  return (
    node.type.endsWith("Expression") ||
    node.type === "Property" ||
    node.type === "TemplateLiteral" ||
    node.type === "SpreadElement" ||
    node.type === "JSXSpreadChild"
  );
}

function* parents(element, { result = false } = {}) {
  for (let child = element, node = child.parent; node; child = node, node = node.parent) {
    if (
      isTransparentExpression(node) ||
      node.type === "JSXFragment" ||
      node.type === "JSXExpressionContainer" ||
      node.type === "ReturnStatement" ||
      node.type === "BlockStatement"
    )
      continue;
    if (node.type === "JSXElement") yield { element: node };
    else if (
      node.type === "LogicalExpression" &&
      (result || node.operator === "&&") &&
      node.right === child
    )
      yield { condition: node.left };
    else if (
      (node.type === "ConditionalExpression" || node.type === "IfStatement") &&
      node.test !== child
    )
      yield { condition: node.test };
    else if (!result || !resultWrapper(node)) break;
  }
}

function mentions(expression, words) {
  const node = unwrapExpression(expression);
  switch (node?.type) {
    case "Identifier":
      return node.name
        .split(/(?=[A-Z][a-z])|(?<=[a-z])(?=[A-Z])|[_$]/)
        .some((word) => words.has(word.toLowerCase()));
    case "MemberExpression":
      return mentions(node.object, words) || mentions(node.property, words);
    case "CallExpression":
      return mentions(node.callee, words) || node.arguments.some((arg) => mentions(arg, words));
    case "UnaryExpression":
      return mentions(node.argument, words);
    case "BinaryExpression":
    case "LogicalExpression":
      return mentions(node.left, words) || mentions(node.right, words);
    case "ConditionalExpression":
      return (
        mentions(node.test, words) ||
        mentions(node.consequent, words) ||
        mentions(node.alternate, words)
      );
    default:
      return false;
  }
}

module.exports = { names, tag, prop, spread, literal, parents, mentions };
