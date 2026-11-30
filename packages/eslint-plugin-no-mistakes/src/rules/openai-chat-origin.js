"use strict";

const { isFunction, traverse, unwrapExpression, unwrapSequence } = require("./async-ast");
const { isReassigned, resolveVariable } = require("./async-target-bindings");
const { classOrigin: originOfClass } = require("./openai-chat-class");
const { resolveModuleBinding } = require("./module-binding");
const {
  SDK,
  OTHER,
  UNKNOWN,
  sdk,
  other,
  unknown,
  constString,
  segmentName,
  pathOf,
  moduleOrigin,
  importOrigin,
  merge,
} = require("./openai-chat-path");

function hasLaterWrite(node, context) {
  const variable = resolveVariable(node, context);
  if (!variable) return false;
  // FunctionName is always "unstable" in isReassigned, including a declaration
  // that is never written again. Only a write after the declaration counts.
  return variable.references.some((reference) => reference.isWrite() && !reference.init);
}

function localCallable(node, context, seen = new Set()) {
  node = unwrapSequence(unwrapExpression(node));
  if (isFunction(node)) return { kind: "function", node };
  if (node.type === "ClassExpression") return { kind: "class", node };
  if (node.type !== "Identifier" || seen.has(node)) return null;
  const variable = resolveVariable(node, context);
  if (!variable || variable.defs.length !== 1) return null;
  const def = variable.defs[0];
  if (
    (def.type === "FunctionName" || def.type === "ClassName" || isFunction(def.node)) &&
    hasLaterWrite(node, context)
  ) {
    return null;
  }
  if (def.type === "FunctionName") return { kind: "function", node: def.node };
  if (def.type === "ClassName") return { kind: "class", node: def.node };
  if (
    def.type !== "Variable" ||
    def.node?.id?.type !== "Identifier" ||
    isReassigned(node, context)
  ) {
    return null;
  }
  const init = unwrapSequence(unwrapExpression(def.node.init));
  if (isFunction(init)) return { kind: "function", node: init };
  if (init?.type === "ClassExpression") return { kind: "class", node: init };
  if (init?.type !== "Identifier") return null;
  const next = new Set(seen);
  next.add(node);
  return localCallable(init, context, next);
}

function classOrigin(classNode, context, modules, seen) {
  return originOfClass(classNode, context, modules, seen, classify);
}

function functionResult(fn, context, modules, seen) {
  if (seen.has(fn)) return unknown();
  const next = new Set(seen);
  next.add(fn);
  if (fn.body.type !== "BlockStatement") return classify(fn.body, context, modules, next);
  const values = [];
  traverse(
    context,
    fn.body,
    (child) => {
      if (child.type === "ReturnStatement") values.push(child.argument || null);
    },
    fn,
  );
  if (values.length === 0) return other();
  return values
    .map((value) => (value ? classify(value, context, modules, next) : other()))
    .reduce(merge);
}

function classifyCall(node, context, modules, seen) {
  const binding = resolveModuleBinding(node, context);
  if (binding) return moduleOrigin(binding, modules);
  const callee = unwrapSequence(unwrapExpression(node.callee));
  const local = localCallable(callee, context);
  if (local?.kind === "function") return functionResult(local.node, context, modules, seen);
  if (local?.kind === "class") {
    return node.type === "NewExpression"
      ? classOrigin(local.node, context, modules, seen)
      : unknown();
  }
  const origin = classify(callee, context, modules, seen);
  if (node.type === "NewExpression") {
    if (origin.status === SDK) return sdk();
    return origin.status === OTHER ? other() : unknown();
  }
  if (origin.status === SDK && origin.segments.length === 0) return sdk();
  return unknown();
}

function concreteOther(node) {
  return (
    node.type === "Literal" ||
    node.type === "TemplateLiteral" ||
    node.type === "ObjectExpression" ||
    node.type === "ArrayExpression" ||
    node.type === "JSXElement" ||
    node.type === "JSXFragment" ||
    node.type === "BinaryExpression" ||
    node.type === "UnaryExpression" ||
    node.type === "UpdateExpression"
  );
}

function restInitializer(def, name) {
  const pattern = def.node?.id;
  if (pattern?.type !== "ObjectPattern") return null;
  for (const prop of pattern.properties) {
    if (prop.type !== "RestElement") continue;
    if (prop.argument?.name === name) return def.node.init;
  }
  return null;
}

function classifyIdentifier(node, context, modules, seen) {
  const variable = resolveVariable(node, context);
  if (!variable || seen.has(variable) || variable.defs.length !== 1) return unknown();
  const def = variable.defs[0];
  if ((def.type === "FunctionName" || def.type === "ClassName") && hasLaterWrite(node, context)) {
    return unknown();
  }
  if (def.type === "FunctionName") return other();
  if (def.type === "ClassName") return classOrigin(def.node, context, modules, seen);
  const fact = resolveModuleBinding(node, context);
  if (fact) return moduleOrigin(fact, modules);
  if (def.type === "Parameter" || def.type === "CatchClause") return unknown();
  const next = new Set(seen);
  next.add(variable);
  // Rest keeps every unread property. A local object stays local; an SDK rest
  // might still hold the chain, so that binding stays unknown.
  const restInit = def.type === "Variable" ? restInitializer(def, node.name) : null;
  if (restInit) {
    if (isReassigned(node, context)) return unknown();
    const origin = classify(restInit, context, modules, next);
    if (origin.status === OTHER) return other();
    return unknown();
  }
  if (
    isReassigned(node, context) ||
    def.type !== "Variable" ||
    def.node?.id?.type !== "Identifier"
  ) {
    return unknown();
  }
  return classify(def.node.init, context, modules, next);
}

function classify(node, context, modules, seen = new Set()) {
  node = unwrapSequence(unwrapExpression(node));
  if (!node) return unknown();
  if (node.type === "NewExpression" || node.type === "CallExpression") {
    return classifyCall(node, context, modules, seen);
  }
  if (node.type === "AwaitExpression") {
    return classify(node.argument, context, modules, seen);
  }
  // yield evaluates to the value passed to next(), not to its operand.
  if (node.type === "YieldExpression") return unknown();
  if (node.type === "AssignmentExpression") {
    const right = classify(node.right, context, modules, seen);
    const logical = node.operator === "||=" || node.operator === "&&=" || node.operator === "??=";
    return logical ? merge(classify(node.left, context, modules, seen), right) : right;
  }
  if (node.type === "ConditionalExpression" || node.type === "LogicalExpression") {
    return merge(
      classify(
        node.type === "ConditionalExpression" ? node.consequent : node.left,
        context,
        modules,
        seen,
      ),
      classify(
        node.type === "ConditionalExpression" ? node.alternate : node.right,
        context,
        modules,
        seen,
      ),
    );
  }
  if (node.type === "ImportExpression") return importOrigin(node, modules);
  if (node.type === "MemberExpression") {
    const peeled = pathOf(node, context, false);
    const origin = classify(peeled.root, context, modules, seen);
    if (origin.status !== SDK) return origin;
    return sdk(origin.segments.concat(peeled.segments));
  }
  if (concreteOther(node) || isFunction(node)) return other();
  if (node.type === "ClassExpression") return classOrigin(node, context, modules, seen);
  if (node.type === "Identifier") return classifyIdentifier(node, context, modules, seen);
  return unknown();
}

module.exports = {
  OTHER,
  SDK,
  UNKNOWN,
  classify,
  constString,
  pathOf,
  segmentName,
};
