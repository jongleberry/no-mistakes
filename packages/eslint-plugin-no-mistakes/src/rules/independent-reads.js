"use strict";

const { unwrapExpression, unwrapTransparentParent } = require("./async-ast");
const { isReassigned, resolveVariable } = require("./async-target-bindings");
const { resolveImportedValue } = require("./configured-runtime-import");

// Only follow simple aliases. A callback parameter may be a pinned connection,
// and a value produced by an await may depend on an earlier read.
function safeArgument(expression, context, handles) {
  let node = unwrapExpression(expression);
  // Following only earlier declarations guarantees progress.
  while (node?.type === "Identifier") {
    const variable = resolveVariable(node, context);
    if (!variable || variable.defs.length !== 1 || handles.has(variable.name)) {
      return false;
    }
    const [def] = variable.defs;
    if (def.type === "Parameter") {
      return (
        def.name.type === "Identifier" &&
        def.node.params.includes(def.name) &&
        !["CallExpression", "NewExpression"].includes(
          unwrapTransparentParent(def.node).parent.type,
        ) &&
        !variable.references.some((ref) => ref.isWrite())
      );
    }
    if (
      def.type !== "Variable" ||
      def.node.id.type !== "Identifier" ||
      def.node.range[1] >= node.range[0] ||
      isReassigned(node, context)
    )
      return false;
    node = unwrapExpression(def.node.init);
  }
  return node?.type === "Literal";
}

function configuredRead(awaited, context, handles, ignored) {
  const call = unwrapExpression(awaited.argument);
  if (call.type !== "CallExpression" || call.optional || ignored(call)) return false;
  const callee = unwrapExpression(call.callee);
  const member = callee.type === "MemberExpression";
  if (member && (callee.optional || callee.computed)) return false;
  const root = member ? unwrapExpression(callee.object) : callee;
  if (root.type !== "Identifier" || isReassigned(root, context)) return false;
  const binding = resolveVariable(root, context);
  const def = binding?.defs[0];
  if (def?.type !== "ImportBinding" || (member && def.node.type !== "ImportNamespaceSpecifier"))
    return false;
  const fact = resolveImportedValue(callee, context);
  return (
    context.options[0].readCallees.some(
      ({ source, imported }) => fact?.source === source && fact.imported === imported,
    ) && call.arguments.every((arg) => safeArgument(arg, context, handles))
  );
}

function plainProperty(prop) {
  return prop.type === "Property" && !prop.computed && prop.kind === "init";
}

// Defaults and computed keys can run code between the awaited calls.
function plainPattern(node) {
  switch (node.type) {
    case "Identifier":
      return true;
    case "RestElement":
      return plainPattern(node.argument);
    case "ArrayPattern":
      return node.elements.every((item) => !item || plainPattern(item));
    case "ObjectPattern":
      return node.properties.every((prop) =>
        prop.type === "RestElement"
          ? plainPattern(prop)
          : plainProperty(prop) && plainPattern(prop.value),
      );
    default:
      return false;
  }
}

function plainValue(node, context) {
  if (node?.type === "Literal") return true;
  if (node?.type === "ArrayExpression") {
    return node.elements.every((item) => !item || plainValue(unwrapExpression(item), context));
  }
  if (node?.type === "ObjectExpression") {
    return node.properties.every(
      (prop) => plainProperty(prop) && plainValue(unwrapExpression(prop.value), context),
    );
  }
  if (node?.type !== "Identifier") return false;
  const binding = resolveVariable(node, context);
  const def = binding?.defs[0];
  return def && (def.type !== "Variable" || def.node.range[1] < node.range[0]);
}

// A loop or callback can impose ordering even when all arguments are
// literals or captured bindings. Check enclosing blocks, including cases.
const orderedContexts = new Set([
  "ForStatement",
  "ForInStatement",
  "ForOfStatement",
  "WhileStatement",
  "DoWhileStatement",
  "CallExpression",
  "NewExpression",
]);

function checkReads(statements, context, ignored, report) {
  for (let node = statements[0]?.parent; node; node = node.parent) {
    if (orderedContexts.has(node.type)) return;
  }
  const handles = new Set(context.options[0].handleNames);
  let first;
  let count = 0;
  function finish() {
    if (count) report(first, count);
    first = undefined;
    count = 0;
  }
  function read(node, statement) {
    if (node?.type !== "AwaitExpression" || !configuredRead(node, context, handles, ignored)) {
      finish();
      return;
    }
    first ??= statement;
    count++;
  }

  // Visit only eagerly evaluated values, in order. Packaging a previous
  // result alongside a read does not pass that result to the read.
  function returned(expression, statement) {
    const node = unwrapExpression(expression);
    if (node?.type === "ObjectExpression") {
      for (const prop of node.properties) {
        if (plainProperty(prop)) {
          returned(prop.value, statement);
        } else finish();
      }
    } else if (node?.type === "ArrayExpression") {
      for (const item of node.elements) {
        if (item) returned(item, statement);
      }
    } else if (!plainValue(node, context)) {
      read(node, statement);
    }
  }

  for (const statement of statements) {
    if (statement.type === "ReturnStatement") {
      returned(statement.argument, statement);
      finish();
    } else if (statement.type === "ExpressionStatement") {
      read(unwrapExpression(statement.expression), statement);
    } else if (
      statement.type === "VariableDeclaration" &&
      ["const", "let", "var"].includes(statement.kind)
    ) {
      for (const decl of statement.declarations) {
        const value = unwrapExpression(decl.init);
        if (value?.type === "AwaitExpression" && plainPattern(decl.id)) {
          read(value, statement);
        } else if (decl.id.type !== "Identifier" || (value && !plainValue(value, context))) {
          finish();
        }
      }
    } else finish();
  }
  finish();
}

module.exports = { checkReads };
