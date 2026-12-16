"use strict";

function statementList(node) {
  return node?.type === "BlockStatement" || node?.type === "Program" || node?.type === "SwitchCase"
    ? node
    : null;
}

function listStatements(list) {
  return list.type === "SwitchCase" ? list.consequent : list.body;
}

// Returns the direct statement in `list` that contains `node`, unless a function boundary
// makes the read callable before the write being judged.
function containingStatement(node, list) {
  let current = node;
  while (current.parent && current.parent !== list) {
    if (/Function/.test(current.parent.type)) return null;
    current = current.parent;
  }
  return current.parent === list ? current : null;
}

function runsBeforeInList(statement, later, list) {
  const statements = listStatements(list);
  const containing = containingStatement(later, list);
  return (
    statements.includes(statement) &&
    containing !== null &&
    statements.indexOf(statement) < statements.indexOf(containing)
  );
}

// A first write inside `try` without a catch is transparent to the statements after the
// try: if it does not run, the exception or abrupt completion also skips those statements.
function tryAlways(statement, later) {
  const block = statement.parent;
  const tryStatement = block?.parent;
  if (
    block?.type !== "BlockStatement" ||
    block.body[0] !== statement ||
    tryStatement?.type !== "TryStatement" ||
    tryStatement.block !== block ||
    tryStatement.handler !== null
  ) {
    return false;
  }
  const list = statementList(tryStatement.parent);
  return list !== null && runsBeforeInList(tryStatement, later, list);
}

// True when the assignment is a statement of a statement list that also holds `later`, so
// it runs whenever `later` does. A write inside an `if`, loop or other nested block may not,
// and neither does one before a nested function that may be called before the write. A switch
// case's unbraced consequent is a statement list; a write in another case may not run.
function always(assignment, later) {
  const statement = assignment.parent;
  const list = statement?.type === "ExpressionStatement" ? statementList(statement.parent) : null;
  if (list === null) return false;
  return runsBeforeInList(statement, later, list) || tryAlways(statement, later);
}

module.exports = { always, containingStatement, listStatements, runsBeforeInList, statementList };
