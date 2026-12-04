"use strict";

const seenCalls = new WeakMap();
const valueIds = new WeakMap();
let valueSerial = 1;

function idFor(value) {
  const found = valueIds.get(value);
  if (found) return found;
  valueIds.set(value, valueSerial);
  return valueSerial++;
}

function tokenFor(bindings, explicit) {
  const parts = explicit.map((value) => {
    if (value === undefined) return "m";
    if (value === null) return "s";
    return idFor(value);
  });
  return [idFor(bindings), ...parts].join(":");
}

function callMemory(fn, bindings, explicit) {
  const token = tokenFor(bindings, explicit);
  let saved = seenCalls.get(fn);
  if (!saved) seenCalls.set(fn, (saved = new Map()));
  return {
    read() {
      return saved.has(token) ? saved.get(token) : undefined;
    },
    write(result) {
      if (result?.kind !== "fixtures") saved.set(token, result);
      return result;
    },
  };
}

module.exports = { callMemory };
