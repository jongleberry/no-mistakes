"use strict";

const { reactTypeStatus, unionTypeStatus } = require("../react-node-type-query");
const { enclosingTypeParameter, nearestDeclarations } = require("./react-nullish-declarations");

const UNSUBSTITUTED = {};

function appliedStatus(annotation, facts, substitutions, seen = new Set()) {
  if (annotation?.type === "TSUnionType" && substitutions) {
    return unionTypeStatus(annotation.types, (part) =>
      appliedStatus(part, facts, substitutions, seen),
    );
  }
  const name =
    annotation?.type === "TSTypeReference" && annotation.typeName?.type === "Identifier"
      ? annotation.typeName.name
      : null;
  if (!name || !substitutions) return reactTypeStatus(annotation, facts);
  const param = enclosingTypeParameter(annotation, name, nearestDeclarations(annotation, name));
  const replacement = substitutions.get(param);
  if (replacement === undefined) return reactTypeStatus(annotation, facts);
  if (replacement === UNSUBSTITUTED || seen.has(param)) return "unresolved";
  return appliedStatus(replacement, facts, substitutions, new Set(seen).add(param));
}

function typeArgumentsOf(type) {
  return type?.typeArguments?.params || type?.typeParameters?.params || [];
}

function withAliasSubstitutions(alias, type, outer) {
  const params = alias.typeParameters?.params ?? [];
  if (!params.length) return outer;
  const args = typeArgumentsOf(type);
  const next = new Map(outer || []);
  for (let index = 0; index < params.length; index += 1)
    next.set(params[index], args[index] ?? params[index].default ?? UNSUBSTITUTED);
  return next;
}

function noteStatus(status, key, incoming) {
  const previous = status.get(key);
  status.set(key, previous && previous !== incoming ? "unresolved" : incoming);
}

// A type with a part the rule cannot read, such as `Omit<T, K>`, may declare any prop. A plain
// imported type says `open: false`: it rarely types `children` or a local prop another way.
function isOpen(classified) {
  return classified?.open ?? !classified?.declared;
}

function intersectedProps(types, classify) {
  const status = new Map();
  let sawObject = false;
  let open = false;
  for (const part of types ?? []) {
    const classified = classify(part);
    if (isOpen(classified)) open = true;
    if (!classified?.props && !classified?.unresolved) continue;
    sawObject = true;
    const keys =
      classified.declared ??
      new Set([...(classified.props ?? []), ...(classified.unresolved ?? [])]);
    for (const key of keys) {
      const incoming = classified.props?.has(key)
        ? "yes"
        : classified.unresolved?.has(key)
          ? "unresolved"
          : "no";
      noteStatus(status, key, incoming);
    }
  }
  if (!sawObject) return { props: null, unresolved: null };
  const props = new Set();
  const unresolved = new Set();
  for (const [key, value] of status) {
    if (value === "yes") props.add(key);
    else if (value === "unresolved") unresolved.add(key);
  }
  return { props, unresolved, declared: new Set(status.keys()), open };
}

module.exports = {
  UNSUBSTITUTED,
  appliedStatus,
  intersectedProps,
  isOpen,
  typeArgumentsOf,
  withAliasSubstitutions,
};
