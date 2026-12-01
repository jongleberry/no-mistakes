"use strict";

const { traverse, unwrapExpression, unwrapSequence } = require("./async-ast");
const { resolveVariable } = require("./async-target-bindings");
const { OTHER, SDK, merge, other, sdk, unknown } = require("./openai-chat-path");

const OBJECT_TYPES = new Set([
  "ObjectExpression",
  "ArrayExpression",
  "ArrowFunctionExpression",
  "ClassExpression",
  "FunctionExpression",
  "ImportExpression",
  "JSXElement",
  "JSXFragment",
  "NewExpression",
]);

function unwrap(node) {
  return unwrapSequence(unwrapExpression(node));
}

function isPrimitive(value, context) {
  if (
    value.type === "TemplateLiteral" ||
    value.type === "BinaryExpression" ||
    value.type === "UpdateExpression" ||
    value.type === "UnaryExpression"
  ) {
    return true;
  }
  if (value.type === "Literal") {
    return !value.regex && (value.value === null || typeof value.value !== "object");
  }
  if (value.type !== "Identifier" || value.name !== "undefined") return false;
  const variable = resolveVariable(value, context);
  return !variable?.defs.some((def) => def.type && def.type !== "ImplicitGlobalVariable");
}

// A primitive or `this` keeps the instance. A new/object return replaces it.
function returnEffect(node, context) {
  const value = unwrap(node);
  if (!value || value.type === "ThisExpression") return "instance";
  if (value.type === "AwaitExpression") return returnEffect(value.argument, context);
  if (isPrimitive(value, context)) return "instance";
  if (OBJECT_TYPES.has(value.type) || (value.type === "Literal" && value.regex)) return "object";
  return "uncertain";
}

function constructorReturns(classNode, context) {
  const ctor = classNode.body?.body?.find(
    (member) => member.kind === "constructor" && member.value,
  );
  const body = ctor?.value?.body;
  if (body?.type !== "BlockStatement") return null;
  const returns = [];
  traverse(
    context,
    body,
    (child) => {
      if (child.type === "ReturnStatement") returns.push(child.argument || null);
    },
    ctor.value,
  );
  if (returns.length === 0) return null;
  const values = [];
  let instance = false;
  let uncertain = false;
  for (const value of returns) {
    const effect = returnEffect(value, context);
    if (effect === "instance") instance = true;
    else {
      values.push(value);
      if (effect === "uncertain") uncertain = true;
    }
  }
  if (values.length === 0) return null;
  const last = body.body.at(-1);
  const tailObject =
    last?.type === "ReturnStatement" && returnEffect(last.argument, context) === "object";
  return { values, fallThrough: instance || uncertain || !tailObject };
}

function classIdentity(classNode, context, modules, seen, classify, callable, functionResult) {
  if (!classNode.superClass) return other();
  // `function Base() { return new OpenAI(); }` supplies that returned instance.
  const local = callable(unwrap(classNode.superClass), context);
  if (local?.kind === "function") return functionResult(local.node, context, modules, seen);
  const superOrigin = classify(classNode.superClass, context, modules, seen);
  if (superOrigin.status === SDK) return sdk();
  return superOrigin.status === OTHER ? other() : unknown();
}

function classOrigin(classNode, context, modules, seen, classify, callable, functionResult) {
  // `class C extends C` is already on this chain.
  if (!classNode || seen.has(classNode)) return unknown();
  const next = new Set(seen);
  next.add(classNode);
  const identity = classIdentity(
    classNode,
    context,
    modules,
    next,
    classify,
    callable,
    functionResult,
  );
  const returned = constructorReturns(classNode, context);
  if (!returned) return identity;
  const pieces = returned.values.map((value) => classify(value, context, modules, next));
  if (returned.fallThrough) pieces.push(identity);
  return pieces.reduce(merge);
}

module.exports = { classOrigin };
