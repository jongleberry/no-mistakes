"use strict";

const { isTransparentExpression } = require("./async-ast");

// Optional chains can skip even non-optional suffixes like obj?.fn(arg).
function shortCircuits(node) {
  for (let part = node; part;) {
    if (part.optional) return true;
    if (part.type === "MemberExpression") part = part.object;
    else if (part.type === "CallExpression") part = part.callee;
    else if (part.type === "TSNonNullExpression") part = part.expression;
    else return false;
  }
  return false;
}

// Only a truthy && result or a falsy || result requires the right operand.
function markRequiredArm(expression, suspended) {
  const operator = expression.operator;
  if (operator === "??") return;
  let child = expression;
  let parent = child.parent;
  while (
    isTransparentExpression(parent) ||
    (parent.type === "LogicalExpression" && parent.operator === operator)
  ) {
    child = parent;
    parent = parent.parent;
  }
  if (parent.test !== child) return;
  const arm = operator === "&&" ? (parent.consequent ?? parent.body) : parent.alternate;
  if (parent.type === "DoWhileStatement") return;
  if (arm) suspended.add(arm);
}

function exitsCase(statement) {
  switch (statement.type) {
    case "BlockStatement":
      return statement.body.some(exitsCase);
    case "IfStatement":
      return (
        statement.alternate && exitsCase(statement.consequent) && exitsCase(statement.alternate)
      );
    case "BreakStatement":
    case "ContinueStatement":
    case "ReturnStatement":
    case "ThrowStatement":
      return true;
    default:
      return false;
  }
}

function markCaseContinuation(branch, child, suspended) {
  if (exitsCase(child)) return;
  const { cases } = branch.parent;
  // Fallthrough enters the next statement list without evaluating its test.
  for (let i = cases.indexOf(branch); i < cases.length; i++) {
    const { consequent } = cases[i];
    const start = cases[i] === branch ? consequent.indexOf(child) + 1 : 0;
    for (let j = start; j < consequent.length; j++) {
      suspended.add(consequent[j]);
      if (exitsCase(consequent[j])) return;
    }
  }
}

// Mark only regions reached after the await completes. A conditional arm
// cannot establish that the surrounding block suspended.
function markContinuation(node, state) {
  const { suspended, skipped, patterns } = state;
  let child = node;
  for (let parent = node.parent; parent; child = parent, parent = parent.parent) {
    switch (parent.type) {
      case "BlockStatement":
        suspended.add(parent);
        break;
      case "TryStatement":
        // Wait until the handler has been visited before marking the outer block.
        if (child === parent.block && !skipped.has(child) && parent.finalizer)
          suspended.add(parent.finalizer);
        return;
      case "LabeledStatement":
        if (skipped.has(parent)) return;
        break;
      case "ForInStatement":
      case "ForOfStatement":
        // The assignment target runs only when an item exists.
        suspended.add(parent.body);
        if (child !== parent.right) return;
        break;
      case "ForStatement":
        if (child !== parent.init && child !== parent.test) return;
        break;
      case "WhileStatement":
        if (child !== parent.test) return;
        break;
      case "DoWhileStatement":
        if (skipped.has(parent) || skipped.has(child)) return;
        break;
      case "SwitchCase":
        if (child !== parent.test) return markCaseContinuation(parent, child, suspended);
        if (parent.parent.cases.find((branch) => branch.test) !== parent) return;
        break;
      case "SwitchStatement":
        for (const branch of parent.cases) suspended.add(branch);
        break;
      case "ConditionalExpression":
      case "IfStatement":
        if (parent.test !== child) return;
        suspended.add(parent.consequent);
        if (parent.alternate) suspended.add(parent.alternate);
        break;
      case "CallExpression":
        if (child !== parent.callee && shortCircuits(parent)) return;
        break;
      case "MemberExpression":
        if (child !== parent.object && shortCircuits(parent)) return;
        break;
      case "VariableDeclarator":
      case "AssignmentExpression":
        // ESTree visits destructuring targets before their input expression.
        if (child.type === "ObjectPattern" || child.type === "ArrayPattern") {
          patterns.add(parent);
          return;
        }
        if (child !== parent.left && ["&&=", "||=", "??="].includes(parent.operator)) return;
        break;
      case "LogicalExpression":
        if (parent.left !== child) return markRequiredArm(parent, suspended);
        break;
      case "AssignmentPattern":
        if (child !== parent.left) return;
        break;
      case "PropertyDefinition":
      case "MethodDefinition":
      case "AccessorProperty":
        if (child !== parent.key) return;
        break;
      case "UnaryExpression":
      case "BinaryExpression":
      case "VariableDeclaration":
      case "ReturnStatement":
      case "ThrowStatement":
      case "YieldExpression":
      case "ObjectPattern":
      case "ArrayPattern":
      case "RestElement":
      case "ClassDeclaration":
      case "ClassExpression":
      case "ClassBody":
      case "JSXExpressionContainer":
      case "JSXAttribute":
      case "JSXSpreadAttribute":
      case "JSXSpreadChild":
      case "JSXOpeningElement":
      case "JSXElement":
      case "JSXFragment":
      case "ExpressionStatement":
      case "AwaitExpression":
      case "ObjectExpression":
      case "Property":
      case "ArrayExpression":
      case "TemplateLiteral":
      case "TaggedTemplateExpression":
      case "NewExpression":
      case "SpreadElement":
      case "SequenceExpression":
      case "ImportExpression":
      case "UpdateExpression":
        break;
      default:
        if (!isTransparentExpression(parent)) return;
    }
  }
}

module.exports = { markContinuation };
