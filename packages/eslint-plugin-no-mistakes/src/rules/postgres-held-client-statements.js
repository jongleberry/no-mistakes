"use strict";

const {
  carryExits,
  consumeLabel,
  normal,
  stopped,
  unionState,
} = require("./postgres-held-client-join");
const { bindClient } = require("./postgres-held-client-holds");
const { execSwitch, execTry } = require("./postgres-held-client-control");
const { execLoop } = require("./postgres-held-client-loops");
const {
  execClass,
  execExpression,
  execFunction,
  recordThrow,
} = require("./postgres-held-client-walk");

function execList(statements, held, state) {
  let current = held;
  for (const statement of statements ?? []) {
    if (!statement || current.mode !== "normal") break;
    const breaks = current.breaks;
    const continues = current.continues;
    const returns = current.returns;
    const stripped =
      breaks || continues || returns
        ? { map: current.map, bindings: current.bindings, mode: current.mode }
        : current;
    const next = execStatement(statement, stripped, state);
    current = carryExits(next, breaks, continues, returns);
  }
  return current;
}

function unknownPoolMark(held) {
  if (held.map.size === 0) return held;
  const map = new Map();
  for (const [key, info] of held.map) {
    map.set(key, { ...info, poolKey: null, unknownPool: true });
  }
  return { ...held, map };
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
      return execClass(statement, held, state);
    case "ReturnStatement": {
      const returned = statement.argument ? execExpression(statement.argument, held, state) : held;
      return returned.mode === "normal"
        ? stopped(returned.map, "return", returned.bindings)
        : returned;
    }
    case "ThrowStatement": {
      const thrown = execExpression(statement.argument, held, state);
      recordThrow(thrown, state);
      return stopped(thrown.map, "return", thrown.bindings);
    }
    case "BreakStatement": {
      const result = stopped(held.map, "break", held.bindings);
      if (statement.label?.name) result.label = statement.label.name;
      return result;
    }
    case "ContinueStatement": {
      const base = statement.label?.name ? unknownPoolMark(held) : held;
      const result = stopped(base.map, "continue", base.bindings);
      if (statement.label?.name) result.label = statement.label.name;
      return result;
    }
    case "IfStatement": {
      const tested = execExpression(statement.test, held, state);
      if (tested.mode !== "normal") return tested;
      const yes = execStatement(statement.consequent, tested, state);
      const no = statement.alternate ? execStatement(statement.alternate, tested, state) : tested;
      return require("./postgres-held-client-join").unionNormal([yes, no], tested);
    }
    case "TryStatement":
      return execTry(statement, held, state, execStatement);
    case "SwitchStatement":
      return execSwitch(statement, held, state, execStatement, execExpression);
    case "WhileStatement":
    case "DoWhileStatement":
    case "ForStatement":
    case "ForInStatement":
    case "ForOfStatement":
      return execLoop(statement, held, state, execStatement, execExpression);
    case "LabeledStatement":
      return consumeLabel(statement.label?.name, execStatement(statement.body, held, state));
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
      const joined = unionState([held, body]);
      return normal(joined.map, joined.bindings);
    }
    default:
      return held;
  }
}

module.exports = { execList, execStatement };
