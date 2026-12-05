"use strict";

function normal(map) {
  return { map, mode: "normal" };
}

function stopped(map, mode) {
  return { map, mode };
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

function unionNormal(states, fallback) {
  const live = states.filter((state) => state?.mode === "normal");
  if (live.length > 0) return normal(unionMaps(live));
  const present = states.length ? states : [fallback];
  const continued = present.flatMap((state) =>
    state?.mode === "continue" ? [state] : state?.extra?.mode === "continue" ? [state.extra] : [],
  );
  const broken = present.filter((state) => state?.mode === "break");
  if (broken.length > 0) {
    const result = stopped(unionMaps(broken), "break");
    if (continued.length > 0) result.extra = stopped(unionMaps(continued), "continue");
    return result;
  }
  if (continued.length > 0) return stopped(unionMaps(continued), "continue");
  return stopped(unionMaps(present), "return");
}

module.exports = { normal, stopped, unionMaps, unionNormal };
