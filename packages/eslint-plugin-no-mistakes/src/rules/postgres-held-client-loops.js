"use strict";

const {
  carryExits,
  collectBreaks,
  collectContinues,
  normal,
  stopped,
  unionNormal,
  unionState,
} = require("./postgres-held-client-join");

function splitBreaks(state) {
  const unlabeled = [];
  const labeled = [];
  for (const item of collectBreaks(state)) {
    (item.label ? labeled : unlabeled).push(item);
  }
  return { unlabeled, labeled };
}

function splitContinues(state) {
  const unlabeled = [];
  const labeled = [];
  for (const item of collectContinues(state)) {
    (item.label ? labeled : unlabeled).push(item);
  }
  return { unlabeled, labeled };
}

function backedgeStates(body) {
  const cont = splitContinues(body);
  const paths = body?.mode === "normal" ? [body, ...cont.unlabeled] : cont.unlabeled;
  if (paths.length === 0) return null;
  const joined = unionState(paths);
  return normal(joined.map, joined.bindings);
}

function hasNewHolds(base, next) {
  if (!next || next.mode !== "normal") return false;
  for (const key of next.map.keys()) {
    if (!base.map.has(key)) return true;
  }
  return false;
}

function execDoWhile(statement, entry, state, execStatement, execExpression) {
  const body1 = execStatement(statement.body, entry, state);
  const back1 = backedgeStates(body1);
  const afterTest1 = back1 && statement.test ? execExpression(statement.test, back1, state) : back1;
  let body2 = null;
  let afterTest2 = null;
  if (hasNewHolds(entry, afterTest1)) {
    const joined = unionState([entry, afterTest1]);
    body2 = execStatement(statement.body, normal(joined.map, joined.bindings), state);
    const back2 = backedgeStates(body2);
    afterTest2 = back2 && statement.test ? execExpression(statement.test, back2, state) : back2;
  }
  const b1 = splitBreaks(body1);
  const b2 = body2 ? splitBreaks(body2) : { unlabeled: [], labeled: [] };
  const c1 = splitContinues(body1);
  const c2 = body2 ? splitContinues(body2) : { labeled: [] };
  const exits = [
    afterTest1?.mode === "normal" ? afterTest1 : null,
    afterTest2?.mode === "normal" ? afterTest2 : null,
    ...b1.unlabeled.map((item) => normal(item.map, item.bindings)),
    ...b2.unlabeled.map((item) => normal(item.map, item.bindings)),
  ].filter(Boolean);
  if (exits.length === 0) {
    const abrupt = afterTest1 && afterTest1.mode !== "normal" ? afterTest1 : body1;
    const base = abrupt.mode === "return" ? abrupt : stopped(abrupt.map, "abrupt", abrupt.bindings);
    return carryExits(
      base,
      [...b1.labeled, ...b2.labeled],
      [...c1.labeled, ...c2.labeled],
      [...(body1.returns ?? []), ...(body2?.returns ?? [])],
    );
  }
  const out = unionNormal(exits, entry);
  return carryExits(
    normal(out.map, out.bindings),
    [...b1.labeled, ...b2.labeled],
    [...c1.labeled, ...c2.labeled],
    [...(body1.returns ?? []), ...(body2?.returns ?? [])],
  );
}

function execLoop(statement, held, state, execStatement, execExpression) {
  let entry = held;
  if (statement.init) {
    entry =
      statement.init.type === "VariableDeclaration"
        ? execStatement(statement.init, entry, state)
        : execExpression(statement.init, entry, state);
  }
  if (entry.mode !== "normal") return entry;
  if (statement.type === "DoWhileStatement") {
    return execDoWhile(statement, entry, state, execStatement, execExpression);
  }
  let header = statement.test ? execExpression(statement.test, entry, state) : entry;
  if (statement.right && header.mode === "normal") {
    header = execExpression(statement.right, header, state);
  }
  if (header.mode !== "normal") return header;
  const body1 = execStatement(statement.body, header, state);
  let back1 = backedgeStates(body1);
  if (statement.update && back1) back1 = execExpression(statement.update, back1, state);
  let afterRetest = null;
  let body2 = null;
  let back2 = null;
  if (back1?.mode === "normal" && (hasNewHolds(header, back1) || back1.map.size > 0)) {
    const joined = unionState([header, back1]);
    const retestIn = normal(joined.map, joined.bindings);
    afterRetest = statement.test ? execExpression(statement.test, retestIn, state) : retestIn;
    if (hasNewHolds(header, back1) && afterRetest.mode === "normal") {
      body2 = execStatement(statement.body, afterRetest, state);
      back2 = backedgeStates(body2);
      if (statement.update && back2) back2 = execExpression(statement.update, back2, state);
    }
  }
  const b1 = splitBreaks(body1);
  const b2 = body2 ? splitBreaks(body2) : { unlabeled: [], labeled: [] };
  const c1 = splitContinues(body1);
  const c2 = body2 ? splitContinues(body2) : { labeled: [] };
  const exits = [
    header,
    back1?.mode === "normal" ? back1 : null,
    afterRetest?.mode === "normal" ? afterRetest : null,
    back2?.mode === "normal" ? back2 : null,
    ...b1.unlabeled.map((item) => normal(item.map, item.bindings)),
    ...b2.unlabeled.map((item) => normal(item.map, item.bindings)),
  ].filter(Boolean);
  const out = unionNormal(exits, header);
  return carryExits(
    normal(out.map, out.bindings),
    [...b1.labeled, ...b2.labeled],
    [...c1.labeled, ...c2.labeled],
    [
      ...(body1.mode === "return" ? [body1] : []),
      ...(body1.returns ?? []),
      ...(body2?.mode === "return" ? [body2] : []),
      ...(body2?.returns ?? []),
    ],
  );
}

module.exports = { execLoop, splitBreaks };
