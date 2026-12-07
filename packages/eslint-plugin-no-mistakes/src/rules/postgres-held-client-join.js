"use strict";

const NON_CLIENT = Symbol("non-client");

const normal = (map, bindings = new Map()) => ({ map, bindings, mode: "normal" });
const stopped = (map, mode, bindings = new Map()) => ({ map, bindings, mode });

function mergeExitList(base, extra) {
  if (!extra?.length) return base;
  const present = base ?? [];
  const added = extra.filter((item) => !present.includes(item));
  return added.length ? [...present, ...added] : present;
}

function carryExits(state, breaks, continues, returns) {
  const nextBreaks = mergeExitList(state.breaks, breaks);
  const nextContinues = mergeExitList(state.continues, continues);
  const nextReturns = mergeExitList(state.returns, returns);
  if (
    nextBreaks === state.breaks &&
    nextContinues === state.continues &&
    nextReturns === state.returns
  ) {
    return state;
  }
  const next = { ...state };
  if (nextBreaks?.length) next.breaks = nextBreaks;
  if (nextContinues?.length) next.continues = nextContinues;
  if (nextReturns?.length) next.returns = nextReturns;
  return next;
}

function labeledExit(entry, body) {
  return carryExits(
    normal(entry.map, entry.bindings),
    [{ label: body.label, map: body.map, bindings: body.bindings }, ...(body.breaks ?? [])],
    body.continues,
    body.returns,
  );
}

function settleExits(items, finalizer, state, exec) {
  if (!items?.length || !finalizer) return items;
  return items.map((item) => {
    const after = exec(finalizer, normal(item.map, item.bindings), state);
    return after.mode === "normal"
      ? { label: item.label, map: after.map, bindings: after.bindings }
      : item;
  });
}

function finishFinally(pending, after, finalizer, state, exec, continuation) {
  if (after.mode !== "normal") return after;
  const breaks = settleExits(pending.breaks, finalizer, state, exec);
  const continues = settleExits(pending.continues, finalizer, state, exec);
  const returns = settleExits(pending.returns, finalizer, state, exec);
  const settled = continuation ?? after;
  if (pending.mode === "normal") {
    return carryExits(normal(settled.map, settled.bindings), breaks, continues, returns);
  }
  const result = stopped(settled.map, pending.mode, settled.bindings);
  if (pending.label) result.label = pending.label;
  return carryExits(result, breaks, continues, returns);
}

function consumeLabel(name, state) {
  if (!name || !state) return state;
  const matched = [];
  const pending = [];
  for (const item of collectBreaks(state)) {
    (item.label === name ? matched : pending).push(item);
  }
  if (matched.length === 0) return state;
  const bases = state.mode === "normal" ? [state] : [];
  const joined = unionState([...bases, ...matched]);
  const result = normal(joined.map, joined.bindings);
  if (pending.length > 0) result.breaks = pending;
  const conts = collectContinues(state);
  const rets = collectReturns(state);
  if (conts.length) result.continues = conts;
  if (rets.length) result.returns = rets;
  return result;
}

function unionMaps(states) {
  const map = new Map();
  for (const state of states) {
    if (!state?.map) continue;
    for (const [key, value] of state.map) {
      const previous = map.get(key);
      const split =
        previous &&
        (previous.poolKey !== value.poolKey || previous.unknownPool !== value.unknownPool);
      map.set(key, split ? { ...value, poolKey: null, unknownPool: true } : value);
    }
  }
  return map;
}

function unionBindings(states, mergedMap) {
  const bindings = new Map();
  const vars = new Set();
  for (const state of states) {
    if (state?.bindings) for (const variable of state.bindings.keys()) vars.add(variable);
  }
  for (const variable of vars) {
    const targets = new Set();
    let lost = false;
    for (const state of states) {
      if (!state?.bindings) continue;
      const target = state.bindings.get(variable);
      if (target !== undefined) targets.add(target);
      else if (state.map?.has(variable)) lost = true;
    }
    if (lost || targets.size !== 1) continue;
    const only = targets.values().next().value;
    if (only === NON_CLIENT) {
      bindings.set(variable, NON_CLIENT);
      continue;
    }
    if (!only || !mergedMap.has(only)) continue;
    if (states.some((state) => state?.map?.has(only) && state.bindings?.get(variable) !== only)) {
      continue;
    }
    bindings.set(variable, only);
  }
  return bindings;
}

function unionState(states) {
  const valid = states.filter(Boolean);
  const map = unionMaps(valid);
  return { map, bindings: unionBindings(valid, map) };
}

function collectByMode(state, mode, field) {
  if (!state) return [];
  const items =
    state.mode === mode
      ? [{ label: state.label ?? null, map: state.map, bindings: state.bindings }]
      : [];
  return state[field] ? items.concat(state[field]) : items;
}

const collectBreaks = (state) => collectByMode(state, "break", "breaks");
const collectContinues = (state) => collectByMode(state, "continue", "continues");
const collectReturns = (state) => collectByMode(state, "return", "returns");

function joinAbrupt(items, subset, mode, lists, returns) {
  const field = `${mode}s`;
  const labels = subset.map((s) => s.label ?? null);
  const uniform = Boolean(labels[0]) && labels.every((l) => l === labels[0]);
  const unlabeled = labels.some((l) => !l);
  const joined = unionState(!uniform && unlabeled ? lists[field].filter((x) => !x.label) : subset);
  const result = stopped(joined.map, uniform || unlabeled ? mode : "abrupt", joined.bindings);
  if (uniform) result.label = labels[0];
  const extra = uniform
    ? items.flatMap((s) => (s.mode === mode ? (s[field] ?? []) : collectByMode(s, mode, field)))
    : unlabeled
      ? lists[field].filter((x) => x.label)
      : lists[field];
  const next = { ...lists, [field]: extra };
  return carryExits(result, next.breaks, next.continues, returns);
}

function unionNormal(states, fallback) {
  const present = states.filter(Boolean);
  const items = present.length ? present : [fallback];
  const breaks = items.flatMap(collectBreaks);
  const continues = items.flatMap(collectContinues);
  const returns = items.flatMap(collectReturns);
  const live = items.filter((state) => state.mode === "normal");
  if (live.length > 0) {
    const joined = unionState(live);
    return carryExits(normal(joined.map, joined.bindings), breaks, continues, returns);
  }
  for (const mode of ["break", "continue"]) {
    const subset = items.filter((state) => state.mode === mode);
    if (subset.length > 0) return joinAbrupt(items, subset, mode, { breaks, continues }, returns);
  }
  const joined = unionState(items);
  return carryExits(stopped(joined.map, "return", joined.bindings), breaks, continues, returns);
}

module.exports = {
  NON_CLIENT,
  carryExits,
  collectBreaks,
  collectContinues,
  collectReturns,
  consumeLabel,
  finishFinally,
  labeledExit,
  normal,
  stopped,
  unionBindings,
  unionMaps,
  unionNormal,
  unionState,
};
