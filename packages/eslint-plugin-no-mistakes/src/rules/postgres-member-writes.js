"use strict";

const { memberPropertyName } = require("./ast-property-name");
const { unwrap } = require("./postgres-cursor-ast");

function isAssignmentTarget(node) {
  let child = node;
  let parent = child?.parent;
  while (parent) {
    if (
      (parent.type === "AssignmentPattern" && parent.left === child) ||
      (parent.type === "RestElement" && parent.argument === child) ||
      parent.type === "ObjectPattern" ||
      parent.type === "ArrayPattern"
    ) {
      child = parent;
    } else if (
      parent.type === "Property" &&
      parent.value === child &&
      parent.parent?.type === "ObjectPattern"
    ) {
      child = parent.parent;
    } else {
      return (
        (parent.type === "AssignmentExpression" && parent.left === child) ||
        ((parent.type === "ForInStatement" || parent.type === "ForOfStatement") &&
          parent.left === child)
      );
    }
    parent = child.parent;
  }
  return false;
}

function wrapped(node) {
  while (node.parent && unwrap(node.parent) === node) node = node.parent;
  return node;
}

// A property write through any local alias also changes the imported object.
function memberPathWritten(variable, keys, context) {
  const pending = new Map([[variable, keys]]);
  for (const [current, remaining] of pending) {
    if (writesThrough(current, remaining, context, pending)) return true;
  }
  return false;
}

function writesThrough(variable, keys, context, pending) {
  return variable.references.some(({ identifier }) => {
    let object = wrapped(identifier);
    for (const [index, key] of keys.entries()) {
      const parent = object.parent;
      if (
        context &&
        parent?.type === "VariableDeclarator" &&
        parent.init === object &&
        parent.id.type === "Identifier"
      ) {
        const { resolveVariable } = require("./postgres-query-text");
        const alias = resolveVariable(parent.id, context);
        if (!alias) return true;
        if (!pending.has(alias)) pending.set(alias, keys.slice(index));
      }

      const member = object.parent;
      if (member?.type !== "MemberExpression" || member.object !== object) return false;
      const name = memberPropertyName(member);
      if (name != null && name !== key) return false;
      object = wrapped(member);
      if (
        isAssignmentTarget(object) ||
        object.parent?.type === "UpdateExpression" ||
        (object.parent?.type === "UnaryExpression" && object.parent.operator === "delete")
      )
        return true;
    }
    return false;
  });
}

module.exports = { memberPathWritten };

// The typed adapter can inspect a declaration in a different source file.
// Index assignment targets once per program and source file.
const programs = new WeakMap();
function typedPathWritten(root, suffix, checker, ts) {
  const { memberWrite } = require("./postgres-no-executor-adapter-option-forward");
  const file = root.getSourceFile();
  if (!programs.has(checker)) programs.set(checker, new WeakMap());
  const files = programs.get(checker);
  if (!files.has(file)) {
    const writes = new Map();
    function visit(node) {
      if (
        (ts.isPropertyAccessExpression(node) || ts.isElementAccessExpression(node)) &&
        memberWrite(node)
      ) {
        const path = [];
        let current = node;
        const seen = new Set();
        while (true) {
          while (ts.isPropertyAccessExpression(current) || ts.isElementAccessExpression(current)) {
            const key = ts.isPropertyAccessExpression(current)
              ? current.name.text
              : ts.isStringLiteralLike(current.argumentExpression)
                ? current.argumentExpression.text
                : null;
            path.unshift(key);
            current = ts.skipOuterExpressions(current.expression);
          }
          if (!ts.isIdentifier(current)) break;
          const symbol = checker.getSymbolAtLocation(current);
          if (!symbol || seen.has(symbol)) break;
          seen.add(symbol);
          if (!writes.has(symbol)) writes.set(symbol, []);
          writes.get(symbol).push(path.slice());
          const declaration = symbol.valueDeclaration;
          if (!declaration || !ts.isVariableDeclaration(declaration) || !declaration.initializer)
            break;
          current = ts.skipOuterExpressions(declaration.initializer);
        }
      }
      ts.forEachChild(node, visit);
    }
    visit(file);
    files.set(file, writes);
  }
  const keys = suffix.slice(1).split(".");
  return files
    .get(file)
    .get(checker.getSymbolAtLocation(root))
    ?.some(
      (path) =>
        path.length <= keys.length && path.every((key, i) => key === null || key === keys[i]),
    );
}
module.exports.typedPathWritten = typedPathWritten;
