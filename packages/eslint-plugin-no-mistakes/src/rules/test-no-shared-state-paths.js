"use strict";

// A path is the keys from a value down to the object a test changes. A null key is one this
// file cannot read. ANYWHERE, always the last key, is the object there and everything below it.
const ANYWHERE = Symbol("anywhere");

function contains(outer, inner) {
  return outer.range[0] <= inner.range[0] && inner.range[1] <= outer.range[1];
}

function below(path, count) {
  let rest = path;
  for (let index = 0; index < count && rest[0] !== ANYWHERE; index += 1) rest = rest.slice(1);
  return rest;
}

// Can a value put at `prefix` hold the object at `path`?
function overlaps(prefix, path) {
  const end = path.indexOf(ANYWHERE);
  if (end === -1 && prefix.length > path.length) return false;
  return prefix
    .slice(0, end === -1 ? prefix.length : end)
    .every((key, index) => key === null || path[index] === null || key === path[index]);
}

// The state for reading `fn`. `given` tells whether its arguments are new objects.
function enterFunction(fn, given, state) {
  return {
    ...state,
    given: new Map(state.given).set(fn, given),
    scope: contains(state.scope, fn) ? state.scope : fn,
  };
}

module.exports = { ANYWHERE, below, contains, enterFunction, overlaps };
