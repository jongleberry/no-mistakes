"use strict";

function matchKind(segments, chain) {
  if (segments.length < chain.length) return "none";
  let hole = false;
  let exact = false;
  for (let start = 0; start <= segments.length - chain.length; start += 1) {
    let mismatch = false;
    let dynamic = false;
    for (let index = 0; index < chain.length; index += 1) {
      const segment = segments[start + index];
      if (segment == null) dynamic = true;
      else if (segment !== chain[index]) {
        mismatch = true;
        break;
      }
    }
    if (mismatch) continue;
    if (dynamic) hole = true;
    else exact = true;
  }
  if (exact) return "violation";
  return hole ? "hole" : "none";
}

function missingHead(segments, chain) {
  if (segments.length === 0 || segments.some((segment) => segment == null)) return false;
  for (let offset = 1; offset < chain.length; offset += 1) {
    const tail = chain.slice(offset);
    if (segments.length < tail.length) continue;
    if (tail.every((segment, index) => segments[index] === segment)) return true;
  }
  return false;
}

function isProperPrefix(segments, chain) {
  if (segments.length >= chain.length) return false;
  return segments.every((segment, index) => segment == null || segment === chain[index]);
}

module.exports = { matchKind, missingHead, isProperPrefix };
