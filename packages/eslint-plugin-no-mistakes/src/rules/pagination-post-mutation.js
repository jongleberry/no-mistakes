"use strict";

const { completionMayThrow } = require("./pagination-completion");
const { resolveVariable } = require("./async-target-bindings");
const { listStatements, runsBeforeInList, statementList } = require("./pagination-statement-lists");
const { containsNode, isLoop } = require("./pagination-control-flow");

const COMPLETES_AFTER_PARTS = new Set([
  "AwaitExpression",
  "CallExpression",
  "MemberExpression",
  "NewExpression",
  "TaggedTemplateExpression",
  "YieldExpression",
]);

function scanChildren(node, excluded, context) {
  return Object.keys(node).some((key) => {
    if (key === "parent") return false;
    const value = node[key];
    return Array.isArray(value)
      ? value.some((child) => completionMayThrowOutside(child, excluded, context))
      : completionMayThrowOutside(value, excluded, context);
  });
}

function scanConditionalBranches(node, excluded, context, branches) {
  if (containsNode(node.test, excluded)) return scanChildren(node, excluded, context);
  const active = branches.find((branch) => containsNode(branch, excluded));
  return completionMayThrowOutside(active, excluded, context);
}

function declarationRunsBeforeNode(declaration, node) {
  const list = statementList(declaration.parent);
  if (list === null) return false;
  return listStatements(list).includes(declaration) && runsBeforeInList(declaration, node, list);
}

function writableInitializedDefinition(definition, node) {
  if (definition.type === "Parameter" || definition.type === "CatchClause") return true;
  if (definition.type !== "Variable") return false;
  if (definition.parent?.kind === "var") return true;
  return (
    definition.parent?.kind === "let" && declarationRunsBeforeNode(definition.node.parent, node)
  );
}

function identifierWriteMayThrow(identifier, context) {
  const variable = context === null ? null : resolveVariable(identifier, context);
  return (
    variable === null ||
    variable.defs.length === 0 ||
    !variable.defs.every((definition) => writableInitializedDefinition(definition, identifier))
  );
}

// Evaluate only work that can follow the mutation on the same path. Work before the call,
// such as an `if` test for an append in its branch, cannot bypass the adjacent exit with
// rows already inserted; neither can a mutually exclusive conditional branch.
function completionMayThrowOutside(node, excluded, context = null) {
  if (!node || typeof node.type !== "string") return false;
  if (node === excluded) return false;
  if (node.range[1] <= excluded.range[0]) return false;
  if (!containsNode(node, excluded)) {
    if (/Function/.test(node.type)) return false;
    return node.range[0] >= excluded.range[1] ? completionMayThrow(node, context) : false;
  }
  if (COMPLETES_AFTER_PARTS.has(node.type)) return true;
  if (isLoop(node)) return true;
  if (node.type === "AssignmentExpression") {
    if (node.left.type !== "Identifier" || identifierWriteMayThrow(node.left, context)) return true;
  }
  if (node.type === "VariableDeclarator" && node.id.type !== "Identifier") return true;
  if (node.type === "IfStatement") {
    return scanConditionalBranches(node, excluded, context, [node.consequent, node.alternate]);
  }
  if (node.type === "ConditionalExpression") {
    return scanConditionalBranches(node, excluded, context, [node.consequent, node.alternate]);
  }
  return scanChildren(node, excluded, context);
}

module.exports = { completionMayThrowOutside };
