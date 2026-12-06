"use strict";

const {
  carryExits,
  collectContinues,
  collectReturns,
  finishFinally,
  normal,
  stopped,
  unionNormal,
  unionState,
} = require("./postgres-held-client-join");
const { splitBreaks } = require("./postgres-held-client-loops");

function statesDiffer(a, b) {
  if (a.map.size !== b.map.size || (a.bindings?.size ?? 0) !== (b.bindings?.size ?? 0)) return true;
  for (const [key, info] of a.map) {
    const other = b.map.get(key);
    if (!other || other.poolKey !== info.poolKey || other.unknownPool !== info.unknownPool) {
      return true;
    }
  }
  if (a.bindings) {
    for (const [variable, target] of a.bindings) {
      if (b.bindings?.get(variable) !== target) return true;
    }
  }
  return false;
}

function execTry(statement, held, state, execStatement) {
  const { recordThrow } = require("./postgres-held-client-walk");
  const collectThrows = Boolean(statement.handler?.body || statement.finalizer);
  const throwState = collectThrows
    ? { map: new Map(held.map), bindings: new Map(held.bindings) }
    : null;
  if (throwState) state.throwStacks.push(throwState);
  let afterTry;
  try {
    afterTry = execStatement(statement.block, held, state);
  } finally {
    if (throwState) state.throwStacks.pop();
  }
  const paths = [];
  const abrupt = [];
  if (afterTry.mode === "normal") paths.push(afterTry);
  else abrupt.push(afterTry);
  if (afterTry.returns?.length) abrupt.push(...afterTry.returns);
  if (statement.handler?.body) {
    const catchJoined = unionState([held, throwState]);
    const afterCatch = execStatement(
      statement.handler.body,
      normal(catchJoined.map, catchJoined.bindings),
      state,
    );
    if (afterCatch.mode === "normal") paths.push(afterCatch);
    else abrupt.push(afterCatch);
    if (afterCatch.returns?.length) abrupt.push(...afterCatch.returns);
  }
  const throwEntry =
    !statement.handler?.body && throwState?.map.size
      ? normal(throwState.map, throwState.bindings)
      : null;
  const pending = paths.length > 0 ? unionNormal(paths, held) : unionNormal(abrupt, held);
  if (!statement.finalizer) {
    if (throwEntry) recordThrow(throwState, state);
    return pending;
  }
  const allBranches = [...paths, ...abrupt];
  if (throwEntry) allBranches.push(throwEntry);
  const finallyJoined = unionState(allBranches.length > 0 ? allBranches : [held]);
  const finallyEntry = normal(finallyJoined.map, finallyJoined.bindings);
  const afterFinally = execStatement(statement.finalizer, finallyEntry, state);
  if (afterFinally.mode !== "normal") return afterFinally;
  const quiet = { ...state, onCall: () => {}, throwStacks: [] };
  const isolated = { ...state, throwStacks: [] };
  if (throwEntry) {
    const afterThrow = statesDiffer(finallyEntry, throwEntry)
      ? execStatement(statement.finalizer, throwEntry, isolated)
      : afterFinally;
    if (afterThrow.mode === "normal") recordThrow(afterThrow, state);
  }
  let continuation = null;
  if ((paths.length > 0 || abrupt.length > 0) && statesDiffer(finallyEntry, pending)) {
    continuation = execStatement(
      statement.finalizer,
      normal(pending.map, pending.bindings),
      isolated,
    );
    if (continuation.mode !== "normal") return continuation;
  }
  return finishFinally(
    pending,
    afterFinally,
    statement.finalizer,
    quiet,
    execStatement,
    continuation,
  );
}

function execSwitch(statement, held, state, execStatement, execExpression) {
  const entry = execExpression(statement.discriminant, held, state);
  if (entry.mode !== "normal") return entry;
  const cases = (statement.cases ?? []).filter(Boolean);
  let selector = entry;
  const selectors = [];
  for (const item of cases) {
    if (item.test && selector.mode === "normal") {
      selector = execExpression(item.test, selector, state);
    }
    selectors.push(item.test ? selector : null);
  }
  const exits = [];
  const labeledBreaks = [];
  const continues = [];
  const returns = [];
  let falling = null;
  for (let i = 0; i < cases.length; i += 1) {
    const item = cases[i];
    const direct = item.test ? selectors[i] : selector;
    const incoming = [direct?.mode === "normal" ? direct : null, falling].filter(Boolean);
    if (incoming.length === 0) continue;
    const joined = unionState(incoming);
    const after = execStatement(
      { type: "BlockStatement", body: item.consequent },
      normal(joined.map, joined.bindings),
      state,
    );
    const { unlabeled, labeled } = splitBreaks(after);
    for (const u of unlabeled) exits.push(normal(u.map, u.bindings));
    labeledBreaks.push(...labeled);
    continues.push(...collectContinues(after));
    returns.push(...collectReturns(after));
    falling = after.mode === "normal" ? normal(after.map, after.bindings) : null;
  }
  if (falling) exits.push(falling);
  if (selector.mode === "normal" && !cases.some((item) => !item.test)) exits.push(selector);
  if (exits.length > 0) {
    return carryExits(unionNormal(exits, entry), labeledBreaks, continues, returns);
  }
  const abrupt = [...labeledBreaks, ...continues, ...returns];
  const joined = abrupt.length > 0 ? unionState(abrupt) : entry;
  const base =
    selector.mode !== "normal"
      ? selector
      : returns.length > 0 && labeledBreaks.length === 0 && continues.length === 0
        ? stopped(unionState(returns).map, "return", unionState(returns).bindings)
        : stopped(joined.map, "abrupt", joined.bindings);
  return carryExits(base, labeledBreaks, continues, returns);
}

module.exports = { execSwitch, execTry };
