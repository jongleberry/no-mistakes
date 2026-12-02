"use strict";

const { traverse, unwrapExpression, unwrapSequence } = require("./async-ast");
const { isReassigned, resolveVariable } = require("./async-target-bindings");
const { OTHER, SDK, merge, other, sdk, unknown } = require("./openai-chat-path");
const { bindingWritten, staticThisWritten } = require("./openai-chat-writes");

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
  // `class Child extends Parent` uses the instance Parent constructs.
  if (local?.kind === "class") {
    return classOrigin(local.node, context, modules, seen, classify, callable, functionResult);
  }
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

function staticName(member) {
  if (member.computed) return undefined;
  if (member.key.type === "PrivateIdentifier") return `#${member.key.name}`;
  if (member.key.type === "Identifier") return member.key.name;
  if (typeof member.key.value !== "string") return undefined;
  return member.key.value;
}

function scanStatic(classNode, name, context) {
  if (
    classNode.body.body.some((member) => member.type === "StaticBlock") ||
    staticThisWritten(classNode, name, context) ||
    (classNode.id && bindingWritten(classNode.id, name, context))
  ) {
    return { state: "unknown" };
  }
  let value = null;
  let blocked = false;
  let found = false;
  const ordered = classNode.body.body
    .filter((member) => member.type !== "PropertyDefinition")
    .concat(classNode.body.body.filter((member) => member.type === "PropertyDefinition"));
  for (const member of ordered) {
    if (!member.static || member.kind === "constructor") continue;
    const key = staticName(member);
    if (key !== name) {
      if (key === undefined) blocked = true;
      continue;
    }
    if (member.kind === "get") {
      value = null;
      blocked = true;
      found = false;
      continue;
    }
    if (member.kind === "set") continue;
    value = member.value ? member.value : null;
    blocked = false;
    found = true;
  }
  if (blocked) return { state: "unknown" };
  if (!found) return { state: "absent" };
  if (!value) return { state: "missing" };
  return { state: "value", node: value };
}

function resolveClass(node, context, seen) {
  node = unwrap(node);
  if (!node || seen.has(node)) return null;
  if (node.type === "ClassDeclaration" || node.type === "ClassExpression") return node;
  if (node.type !== "Identifier") return null;
  if (isReassigned(node, context)) return null;
  const variable = resolveVariable(node, context);
  if (!variable || variable.defs.length !== 1) return null;
  const def = variable.defs[0];
  if (def.type === "ClassName") return def.node;
  if (def.type !== "Variable" || def.node?.id?.type !== "Identifier") return null;
  const next = new Set(seen);
  next.add(node);
  return resolveClass(def.node.init, context, next);
}

function inheritedStatic(classNode, name, context, modules, seen, classify) {
  if (!classNode || seen.has(classNode)) return { state: "unknown" };
  const next = new Set(seen);
  next.add(classNode);
  const owned = scanStatic(classNode, name, context);
  if (owned.state !== "absent") return owned;
  if (!classNode.superClass) return { state: "missing" };
  if (bindingWritten(classNode.superClass, name, context)) return { state: "unknown" };
  const parent = resolveClass(classNode.superClass, context, next);
  if (parent) return inheritedStatic(parent, name, context, modules, next, classify);
  const origin = classify(classNode.superClass, context, modules, next);
  if (origin.status === OTHER) return { state: "missing" };
  return { state: "unknown" };
}

function classStaticMember(root, name, context, modules, seen, classify) {
  const classNode = resolveClass(root, context, seen);
  if (!classNode) return null;
  if (typeof name !== "string") return { state: "unknown" };
  if (bindingWritten(root, name, context)) return { state: "unknown" };
  return inheritedStatic(classNode, name, context, modules, seen, classify);
}

module.exports = { classOrigin, classStaticMember };
