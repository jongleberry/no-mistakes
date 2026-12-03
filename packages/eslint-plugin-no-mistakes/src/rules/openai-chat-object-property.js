"use strict";

const { declarationKey } = require("./openai-chat-path");
const { arrayPropertyBlocked, propertyBlocked } = require("./openai-chat-writes");

function tracksBlocked(tracks, tail, context, checkLength = false, shallowOnly = false) {
  return tracks.some(({ variables, base }) => {
    const path = base.concat(tail);
    const lengthPath = base.concat("length");
    if (!checkLength)
      return variables.some((v) =>
        propertyBlocked(v, path, context, new Set(), false, shallowOnly),
      );
    return variables.some(
      (v) =>
        arrayPropertyBlocked(v, path, context, { base, shallowOnly }) ||
        arrayPropertyBlocked(v, lengthPath, context, { base }),
    );
  });
}

// A later data property wins. A spread, `__proto__`, getter, write, or unknown key does not.
function lookup(found, name, context, shallowOnly = false) {
  if (tracksBlocked(found.tracks, [name], context, false, shallowOnly)) return undefined;
  let value = null;
  let blocked = false;
  let getter = false;
  for (const prop of found.object.properties) {
    if (prop.type === "SpreadElement") {
      blocked = true;
      continue;
    }
    const key = declarationKey(prop, context);
    if (key === undefined || (!prop.computed && !prop.method && key === "__proto__")) {
      blocked = true;
      getter ||= prop.kind === "get";
      continue;
    }
    if (key === name) {
      if (prop.kind === "get" || prop.kind === "set") {
        value = null;
        getter ||= prop.kind === "get";
        blocked = getter;
      } else {
        value = prop.value;
        blocked = false;
        getter = false;
      }
    }
  }
  return blocked ? undefined : (value ?? null);
}

module.exports = { lookup, tracksBlocked };
