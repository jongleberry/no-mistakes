"use strict";

const { fetchInvocation, isFetchCall } = require("./fetch-call");
const { unwrapExpression } = require("./rules/async-ast");

const DEFAULT_SELECTOR_ATTRIBUTES = ["data-testid", "data-pw"];
const DEFAULT_NAMING_PATTERN = "^[a-z][a-z0-9]*(?:-[a-z0-9]+)*$";
const INTERACTIVE_ELEMENTS = new Set(["button", "input", "select", "textarea"]);
const SELECTOR_METHODS = new Set([
  "$",
  "$$",
  "$eval",
  "$$eval",
  "check",
  "click",
  "dblclick",
  "dragAndDrop",
  "fill",
  "focus",
  "frameLocator",
  "getByTestId",
  "hover",
  "locator",
  "press",
  "selectOption",
  "setInputFiles",
  "tap",
  "textContent",
  "type",
  "uncheck",
  "waitForSelector",
]);

function options(context) {
  return context.options[0] || {};
}

function selectorAttributes(option) {
  return option.selectorAttributes || DEFAULT_SELECTOR_ATTRIBUTES;
}

function canonicalAttribute(option) {
  return option.canonicalAttribute || "data-pw";
}

function isSelectorAttribute(name, attrs) {
  return attrs.includes(name);
}

function attributeName(attribute) {
  if (!attribute || attribute.type !== "JSXAttribute") {
    return null;
  }
  if (attribute.name.type !== "JSXIdentifier") {
    return null;
  }
  return attribute.name.name;
}

function literalString(node) {
  const target = unwrapExpression(node);
  if (target?.type === "Literal" && typeof target.value === "string") {
    return target.value;
  }
  if (target?.type === "TemplateLiteral" && target.expressions.length === 0) {
    return target.quasis.map((quasi) => quasi.value.raw).join("");
  }
  return null;
}

function staticTemplate(node) {
  const target = unwrapExpression(node);
  if (target && target.type === "TemplateLiteral" && target.expressions.length > 0) {
    return target.quasis.some((quasi) => quasi.value.raw.length > 0);
  }
  return false;
}

function jsxAttributeExpression(attribute) {
  if (!attribute.value) {
    return null;
  }
  if (attribute.value.type === "JSXExpressionContainer") {
    return attribute.value.expression;
  }
  return attribute.value;
}

function selectorLiteral(attribute) {
  const expression = jsxAttributeExpression(attribute);
  if (!expression) {
    return null;
  }
  return literalString(expression);
}

function callMethodName(node) {
  if (node.callee.type === "MemberExpression" && !node.callee.computed) {
    return node.callee.property.name;
  }
  if (node.callee.type === "Identifier") {
    return node.callee.name;
  }
  return null;
}

function isSelectorCall(node) {
  const name = callMethodName(node);
  return Boolean(name && SELECTOR_METHODS.has(name));
}

// The attribute value when the whole selector is one `[attribute=value]`. A longer
// selector matches other elements. `css=` and `*` do not change what it matches.
function exactAttributeValue(source, attrs) {
  for (const attr of attrs) {
    const escaped = attr.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
    const match = new RegExp(
      `^\\s*(?:css=\\s*)?\\*?\\[\\s*${escaped}\\s*=\\s*(?:"([^"]*)"|'([^']*)'|([^\\s\\]]+))(?:[is]|\\s+[is])?\\s*\\]\\s*$`,
    ).exec(source);
    if (match) return match[1] ?? match[2] ?? match[3];
  }
  return null;
}

function isStringLiteralNode(node) {
  return literalString(node) !== null;
}

function isStaticString(node) {
  return Boolean(node && isStringLiteralNode(node));
}

function selectorValueNode(attribute) {
  const expression = unwrapExpression(jsxAttributeExpression(attribute));
  return expression && expression.type !== "JSXEmptyExpression" ? expression : null;
}

function isTestFile(filename) {
  return /\.(?:test|spec)\.[cm]?[jt]sx?$/.test(filename);
}

// Static identifiers and literal property names can be spelled with escapes.
// If the host omits source text, let the AST decide as usual.
function mayContainName(context, name) {
  const text = context.sourceCode?.text;
  return typeof text !== "string" || text.includes(name) || text.includes("\\");
}

function mayContainAnyName(context, names) {
  const text = context.sourceCode?.text;
  if (typeof text !== "string") return true;
  return text.includes("\\") || names.some((name) => text.includes(name));
}

const TEST_REGISTRATION =
  /(?:\b(?:afterAll|afterEach|beforeAll|beforeEach|describe|it|test)\b|@jest\/globals|vitest)/;

function mayContainTestRegistration(context) {
  const text = context.sourceCode?.text;
  return typeof text !== "string" || text.includes("\\") || TEST_REGISTRATION.test(text);
}

function rule(meta, create) {
  return { meta, create };
}

module.exports = {
  DEFAULT_NAMING_PATTERN,
  attributeName,
  callMethodName,
  canonicalAttribute,
  exactAttributeValue,
  INTERACTIVE_ELEMENTS,
  fetchInvocation,
  isFetchCall,
  isSelectorAttribute,
  isSelectorCall,
  isTestFile,
  isStringLiteralNode,
  isStaticString,
  literalString,
  mayContainAnyName,
  mayContainName,
  mayContainTestRegistration,
  options,
  rule,
  selectorAttributes,
  selectorLiteral,
  selectorValueNode,
  staticTemplate,
};
