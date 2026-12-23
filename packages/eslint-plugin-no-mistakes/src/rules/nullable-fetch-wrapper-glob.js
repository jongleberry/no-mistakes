"use strict";

// Whether a path glob can match any path `getterPath` returns. Such a path has no
// `#`, pairs every brace as `{}`, ends in `/` only when it is `/`, and is never
// made of placeholders and slashes alone. The search walks the glob and those
// rules together, so it rejects a glob only when no path exists.
const CLASSES = ["{", "}", "/", "a"];
const START = { open: false, last: "start", placeholder: false, text: false };

function step(state, char) {
  if (state.open) {
    return char === "}" ? { ...state, open: false, last: "other", placeholder: true } : null;
  }
  if (char === "}") return null;
  if (char === "{") return { ...state, open: true };
  if (char === "/") return { ...state, last: state.last === "start" ? "root" : "slash" };
  return { ...state, last: "other", text: true };
}

function complete({ open, last, placeholder, text }) {
  return !open && last !== "start" && last !== "slash" && (!placeholder || text);
}

// The same tokens `patternToRegExp` reads: `**/`, `**`, `*`, `?` and one character.
function tokenize(glob) {
  return glob.match(/\*\*\/|\*\*|[\s\S]/g) ?? [];
}

function classOf(char) {
  if (char === "?" || char === "#") return null;
  return CLASSES.includes(char) ? char : "a";
}

// Each move is `[characters it may read, next position, inside a `**/`]`.
function moves(token, position, inside) {
  const next = position + 1;
  const segment = CLASSES.filter((char) => char !== "/");
  if (token === "**/") {
    const open = [
      [CLASSES, position, true],
      [["/"], next, false],
    ];
    return inside ? open : [...open, [null, next, false]];
  }
  if (token === "**") {
    return [
      [CLASSES, position, false],
      [null, next, false],
    ];
  }
  if (token === "*") {
    return [
      [segment, position, false],
      [null, next, false],
    ];
  }
  if (token === "?") return [[segment, next, false]];
  const char = classOf(token);
  return char ? [[[char], next, false]] : [];
}

function canMatchPath(glob) {
  const tokens = tokenize(glob);
  const queue = [[0, false, START]];
  const seen = new Set();
  for (const [position, inside, state] of queue) {
    const key = JSON.stringify([position, inside, state]);
    if (seen.has(key)) continue;
    seen.add(key);
    if (position === tokens.length) {
      if (complete(state)) return true;
      continue;
    }
    for (const [chars, next, stays] of moves(tokens[position], position, inside)) {
      if (chars === null) queue.push([next, stays, state]);
      for (const char of chars ?? []) {
        const after = step(state, char);
        if (after) queue.push([next, stays, after]);
      }
    }
  }
  return false;
}

module.exports = { canMatchPath };
