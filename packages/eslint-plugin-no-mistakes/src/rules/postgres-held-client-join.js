"use strict";

function normal(map) {
  return { map, mode: "normal" };
}

function stopped(map, mode) {
  return { map, mode };
}

function carryBreaks(state, breaks) {
  if (!breaks?.length) return state;
  const present = state.breaks ?? [];
  const added = breaks.filter((item) => !present.includes(item));
  if (added.length === 0) return state;
  return { ...state, breaks: [...present, ...added] };
}

function labeledExit(entry, body) {
  return carryBreaks(normal(entry.map), [
    { label: body.label, map: body.map },
    ...(body.breaks ?? []),
  ]);
}

function settleBreaks(breaks, finalizer, state, exec) {
  if (!breaks?.length || !finalizer) return breaks;
  return breaks.map((item) => {
    const after = exec(finalizer, normal(item.map), state);
    return { label: item.label, map: after.mode === "normal" ? after.map : item.map };
  });
}

function finishFinally(pending, after, finalizer, state, exec) {
  if (after.mode !== "normal") return after;
  const breaks = settleBreaks(pending.breaks, finalizer, state, exec);
  if (pending.mode === "normal") return carryBreaks(normal(after.map), breaks);
  const result = stopped(after.map, pending.mode);
  if (pending.label) result.label = pending.label;
  if (breaks?.length) result.breaks = breaks;
  if (pending.extra) result.extra = pending.extra;
  return result;
}

function consumeLabel(name, state) {
  if (!name || !state) return state;
  const matched = [];
  const pending = [];
  if (state.mode === "break" && state.label) {
    (state.label === name ? matched : pending).push({ label: state.label, map: state.map });
  }
  for (const item of state.breaks ?? []) {
    (item.label === name ? matched : pending).push(item);
  }
  if (matched.length === 0) return state;
  const bases = state.mode === "normal" ? [state] : [];
  const result = normal(unionMaps([...bases, ...matched]));
  if (pending.length > 0) result.breaks = pending;
  if (state.extra) result.extra = state.extra;
  return result;
}

function unionMaps(states) {
  const map = new Map();
  for (const state of states) {
    if (!state) continue;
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

function labeledBreaks(state) {
  if (!state) return [];
  const items =
    state.mode === "break" && state.label ? [{ label: state.label, map: state.map }] : [];
  return state.breaks ? items.concat(state.breaks) : items;
}

function unionNormal(states, fallback) {
  const live = states.filter((state) => state?.mode === "normal");
  if (live.length > 0) {
    const result = normal(unionMaps(live));
    const breaks = states.flatMap(labeledBreaks);
    return breaks.length > 0 ? carryBreaks(result, breaks) : result;
  }
  const present = states.length ? states : [fallback];
  const continued = present.flatMap((state) =>
    state?.mode === "continue" ? [state] : state?.extra?.mode === "continue" ? [state.extra] : [],
  );
  const broken = present.filter((state) => state?.mode === "break");
  if (broken.length > 0) {
    const result = stopped(unionMaps(broken), "break");
    const labels = broken.map((state) => state.label ?? null);
    const uniform = labels[0] && labels.every((label) => label === labels[0]);
    if (uniform) result.label = labels[0];
    const nested = broken.flatMap((state) => state.breaks ?? []);
    if (!uniform) {
      const labeled = broken.flatMap(labeledBreaks);
      if (labeled.length > 0) result.breaks = labeled;
    } else if (nested.length > 0) result.breaks = nested;
    if (continued.length > 0) result.extra = stopped(unionMaps(continued), "continue");
    return result;
  }
  if (continued.length > 0) return stopped(unionMaps(continued), "continue");
  return stopped(unionMaps(present), "return");
}

module.exports = {
  carryBreaks,
  consumeLabel,
  finishFinally,
  labeledExit,
  normal,
  stopped,
  unionMaps,
  unionNormal,
};
