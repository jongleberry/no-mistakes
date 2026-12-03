"use strict";

const { unwrapExpression, unwrapSequence } = require("./async-ast");
const { isReassigned, resolveVariable, staticImportSource } = require("./async-target-bindings");
const { singleInit } = require("./openai-chat-callable");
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

function externalDestructureHops(node, def, context, modules, remaining) {
  const prop = def.name?.parent;
  if (prop?.type !== "Property" || prop.parent?.type !== "ObjectPattern" || prop.value !== def.name)
    return null;
  if (def.node?.id !== prop.parent || isReassigned(node, context)) return null;
  const name = declarationKey(prop, context);
  let init = unwrapSequence(unwrapExpression(def.node.init));
  for (let hops = 1; name != null && init?.type === "Identifier" && hops <= remaining; hops += 1) {
    const variable = resolveVariable(init, context);
    if (!variable || variable.defs.length !== 1 || propertyBlocked(variable, [name], context))
      return null;
    const source = staticImportSource(variable.defs[0]);
    if (source) return modules.has(source) ? null : hops;
    init = unwrapSequence(unwrapExpression(singleInit(init, context)));
  }
  return null;
}

module.exports = { lookup, externalDestructureHops, tracksBlocked };
