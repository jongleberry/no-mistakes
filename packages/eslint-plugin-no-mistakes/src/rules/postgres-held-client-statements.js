"use strict";

const {
  bindClient,
  normal,
  stopped,
  unionMaps,
  unionNormal,
} = require("./postgres-held-client-holds");
const { execClass, execExpression, execFunction } = require("./postgres-held-client-walk");

function execList(statements, held, state) {
  let current = held;
  for (const statement of statements ?? []) {
    if (!statement || current.mode !== "normal") break;
    current = execStatement(statement, current, state);
  }
  return current;
}

function continueState(body) {
  if (body?.mode === "normal") return body;
  if (body?.mode === "continue") return normal(body.map);
  if (body?.extra?.mode === "continue") return normal(body.extra.map);
  return null;
}

function execLoop(statement, held, state) {
  let entry = held;
  if (statement.init) {
    entry =
      statement.init.type === "VariableDeclaration"
        ? execStatement(statement.init, entry, state)
        : execExpression(statement.init, entry, state);
  }
  if (entry.mode !== "normal") return entry;
  if (statement.type === "DoWhileStatement") {
    const body = revisit(statement, entry, execStatement(statement.body, entry, state), state);
    if (statement.test) execExpression(statement.test, continueState(body) ?? entry, state);
    if (body.mode === "return") return body;
    return normal(body.map);
  }
  if (statement.test) entry = execExpression(statement.test, entry, state);
  if (statement.right) entry = execExpression(statement.right, entry, state);
  if (entry.mode !== "normal") return entry;
  const body = revisit(statement, entry, execStatement(statement.body, entry, state), state);
  if (statement.update && body.mode === "normal") execExpression(statement.update, body, state);
  // A `return` leaves the loop only on the zero-iteration path.
  if (body.mode === "return") return normal(entry.map);
  // A loop can exit without running a `release()` that sits in its body.
  return normal(unionMaps([entry, body]));
}

function revisit(statement, entry, body, state) {
  if (body?.mode !== "normal") return body;
  for (const key of body.map.keys()) {
    if (!entry.map.has(key)) {
      return execStatement(statement.body, normal(unionMaps([entry, body])), state);
    }
  }
  return body;
}

function execTry(statement, held, state) {
  const afterTry = execStatement(statement.block, held, state);
  const paths = [];
  const abrupt = [];
  if (afterTry.mode === "normal") paths.push(afterTry);
  else abrupt.push(afterTry);
  if (statement.handler?.body) {
    const catchHeld = afterTry.mode === "normal" ? held : normal(unionMaps([held, afterTry]));
    const afterCatch = execStatement(statement.handler.body, catchHeld, state);
    if (afterCatch.mode === "normal") paths.push(afterCatch);
    else abrupt.push(afterCatch);
  }
  const pending = paths.length > 0 ? unionNormal(paths, held) : unionNormal(abrupt, held);
  if (!statement.finalizer) return pending;
  // A throw inside `try` can skip a `release()` that is not in `finally`.
  const finallyEntry =
    paths.length > 0 ? normal(unionMaps(paths)) : normal(unionMaps([held, afterTry]));
  const afterFinally = execStatement(statement.finalizer, finallyEntry, state);
  if (afterFinally.mode !== "normal") return afterFinally;
  if (pending.mode === "normal") return normal(afterFinally.map);
  const result = stopped(afterFinally.map, pending.mode);
  if (pending.extra) result.extra = pending.extra;
  return result;
}

function execSwitch(statement, held, state) {
  const entry = execExpression(statement.discriminant, held, state);
  if (entry.mode !== "normal") return entry;
  const exits = [];
  let falling = null;
  let selector = entry;
  for (const item of statement.cases ?? []) {
    if (!item) continue;
    // A case test affects later tests and the no-match exit, not a fallthrough body.
    if (item.test) selector = execExpression(item.test, selector, state);
    const opened = falling ? normal(unionMaps([selector, falling])) : selector;
    const after = execList(item.consequent, opened, state);
    if (after.mode === "break") exits.push(normal(after.map));
    else if (after.mode !== "normal") exits.push(after);
    falling = after.mode === "normal" ? after : null;
  }
  if (falling) exits.push(falling);
  if (!(statement.cases ?? []).some((item) => item && !item.test)) exits.push(selector);
  return unionNormal(exits, entry);
}

function execStatement(statement, held, state) {
  if (!statement || held.mode !== "normal") return held;
  switch (statement.type) {
    case "BlockStatement":
      return execList(statement.body, held, state);
    case "ExpressionStatement":
      return execExpression(statement.expression, held, state);
    case "VariableDeclaration": {
      let current = held;
      for (const declarator of statement.declarations ?? []) {
        if (!declarator || current.mode !== "normal") continue;
        if (declarator.init) current = execExpression(declarator.init, current, state);
        if (current.mode === "normal") {
          current = bindClient(declarator.id, declarator.init, current, state.context, state.env);
        }
      }
      return current;
    }
    case "FunctionDeclaration":
      execFunction(statement, normal(new Map()), state);
      return held;
    case "ClassDeclaration":
      execClass(statement, held, state);
      return held;
    case "ReturnStatement":
      if (statement.argument) execExpression(statement.argument, held, state);
      return stopped(held.map, "return");
    case "ThrowStatement": {
      const thrown = execExpression(statement.argument, held, state);
      return stopped(thrown.map, "return");
    }
    case "BreakStatement":
      return stopped(held.map, "break");
    case "ContinueStatement":
      return stopped(held.map, "continue");
    case "IfStatement": {
      const tested = execExpression(statement.test, held, state);
      if (tested.mode !== "normal") return tested;
      const yes = execStatement(statement.consequent, tested, state);
      const no = statement.alternate ? execStatement(statement.alternate, tested, state) : tested;
      return unionNormal([yes, no], tested);
    }
    case "TryStatement":
      return execTry(statement, held, state);
    case "SwitchStatement":
      return execSwitch(statement, held, state);
    case "WhileStatement":
    case "DoWhileStatement":
    case "ForStatement":
    case "ForInStatement":
    case "ForOfStatement":
      return execLoop(statement, held, state);
    case "LabeledStatement":
      return execStatement(statement.body, held, state);
    case "ExportNamedDeclaration":
      return statement.declaration ? execStatement(statement.declaration, held, state) : held;
    case "ExportDefaultDeclaration": {
      const declaration = statement.declaration;
      if (!declaration) return held;
      if (declaration.type === "FunctionDeclaration" || declaration.type === "ClassDeclaration") {
        return execStatement(declaration, held, state);
      }
      return execExpression(declaration, held, state);
    }
    case "ImportDeclaration":
    case "EmptyStatement":
    case "DebuggerStatement":
      return held;
    case "WithStatement": {
      const object = execExpression(statement.object, held, state);
      if (object.mode !== "normal") return object;
      const body = execStatement(statement.body, object, state);
      return normal(unionMaps([held, body]));
    }
    default:
      return held;
  }
}

module.exports = { execList, execStatement };
