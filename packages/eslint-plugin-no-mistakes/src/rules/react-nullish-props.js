"use strict";

const { unwrapSequence } = require("./async-ast");
const { enclosingTypeParameter, nearestDeclarations } = require("./react-nullish-declarations");
const { externalProps } = require("./react-nullish-library-types");
const {
  UNSUBSTITUTED,
  appliedStatus,
  intersectedProps,
  withAliasSubstitutions,
} = require("./react-nullish-substitutions");
const {
  assertedType,
  computedKey,
  keyName,
  reactTypeStatus,
  typeAnnotation,
  typeName,
} = require("../react-node-types");

function noteStatus(status, key, incoming) {
  const previous = status.get(key);
  status.set(key, previous && previous !== incoming ? "unresolved" : incoming);
}

function mergeInterfaces(declarations, facts, seen, type, substitutions) {
  if (declarations.some((item) => seen.has(item))) return { props: null, unresolved: null };
  for (const item of declarations) seen.add(item);
  try {
    return mergeInterfaceBody(declarations, facts, seen, type, substitutions);
  } finally {
    for (const item of declarations) seen.delete(item);
  }
}

function mergeInterfaceBody(declarations, facts, seen, type, substitutions) {
  const status = new Map();
  const inheritedDeclared = new Set();
  const inheritedProps = new Set();
  const inheritedUnresolved = new Set();
  let open = false;
  for (const declaration of declarations) {
    const applied = withAliasSubstitutions(declaration, type, substitutions);
    const own = classifiedProps(
      { type: "TSTypeLiteral", members: declaration.body?.body ?? [] },
      facts,
      seen,
      applied,
    );
    for (const key of own.declared) {
      const incoming = own.props.has(key) ? "yes" : own.unresolved.has(key) ? "unresolved" : "no";
      noteStatus(status, key, incoming);
    }
    for (const heritage of declaration.extends || []) {
      const inherited = inheritedFacts(heritage, facts, seen, applied);
      if (!inherited?.declared || inherited.open) open = true;
      for (const key of inherited?.declared || []) inheritedDeclared.add(key);
      for (const key of inherited?.props || []) inheritedProps.add(key);
      for (const key of inherited?.unresolved || []) inheritedUnresolved.add(key);
    }
  }
  const props = new Set();
  const unresolved = new Set();
  for (const [key, value] of status) {
    if (value === "yes") props.add(key);
    else if (value === "unresolved") unresolved.add(key);
  }
  for (const key of inheritedProps) if (!status.has(key)) props.add(key);
  for (const key of inheritedUnresolved)
    if (!status.has(key) && !props.has(key)) unresolved.add(key);
  for (const key of status.keys()) inheritedDeclared.add(key);
  return { props, unresolved, declared: inheritedDeclared, open };
}

function inheritedFacts(heritage, facts, seen, substitutions) {
  const expression = heritage?.expression;
  const name = expression?.type === "Identifier" ? expression.name : null;
  const nested = name && nearestDeclarations(heritage, name);
  if (!nested)
    return externalProps(heritage, name, facts, (type) =>
      classifiedProps(type, facts, seen, substitutions),
    );
  if (nested.some((item) => seen.has(item))) return null;
  if (nested.length === 1 && nested[0].type === "TSTypeAliasDeclaration")
    return classifiedAlias(nested[0], heritage, facts, seen, substitutions);
  if (nested.every((item) => item.type === "TSInterfaceDeclaration"))
    return mergeInterfaces(nested, facts, seen, heritage, substitutions);
  return { props: null, unresolved: null };
}

function classifiedAlias(alias, type, facts, seen, substitutions) {
  seen.add(alias);
  try {
    return classifiedProps(
      alias.typeAnnotation,
      facts,
      seen,
      withAliasSubstitutions(alias, type, substitutions),
    );
  } finally {
    seen.delete(alias);
  }
}

function classifiedProps(type, facts, seen = new Set(), substitutions = null) {
  if (type?.type === "TSIntersectionType") {
    const merged = intersectedProps(type.types, (part) =>
      classifiedProps(part, facts, seen, substitutions),
    );
    // The part this file cannot read may narrow the same prop.
    return facts.libraryTypes && merged.open ? { props: null, unresolved: null } : merged;
  }
  if (type?.type === "TSTypeLiteral") {
    const props = new Set();
    const unresolved = new Set();
    const declared = new Set();
    for (const member of type.members) {
      const getter = member.type === "TSMethodSignature" && member.kind === "get";
      if (member.type !== "TSPropertySignature" && !getter) continue;
      const name = member.computed ? computedKey(member.key, facts.context) : keyName(member.key);
      if (name == null) continue;
      declared.add(name);
      const annotation = getter
        ? typeAnnotation({ typeAnnotation: member.returnType })
        : typeAnnotation(member);
      const status = appliedStatus(annotation, facts, substitutions);
      if (status === "yes") props.add(name);
      else if (status === "unresolved") unresolved.add(name);
    }
    return { props, unresolved, declared };
  }
  const name = typeName(type);
  const local = name && !name.includes(".") ? nearestDeclarations(type, name) : null;
  const parameter = name && !name.includes(".") ? enclosingTypeParameter(type, name, local) : null;
  if (local?.some((item) => seen.has(item)) && !parameter) return { props: null, unresolved: null };
  if (parameter) {
    const supplied = substitutions?.get(parameter);
    if (supplied === UNSUBSTITUTED || seen.has(parameter)) return { props: null, unresolved: null };
    if (supplied) {
      seen.add(parameter);
      try {
        return classifiedProps(supplied, facts, seen, substitutions);
      } finally {
        seen.delete(parameter);
      }
    }
    seen.add(parameter);
    try {
      return parameter.constraint
        ? classifiedProps(parameter.constraint, facts, seen, substitutions)
        : { props: null, unresolved: null };
    } finally {
      seen.delete(parameter);
    }
  }
  if (local?.some((item) => item.type === "ClassDeclaration" || item.type === "TSEnumDeclaration"))
    return { props: null, unresolved: null };
  if (local?.length === 1 && local[0].type === "TSTypeAliasDeclaration")
    return classifiedAlias(local[0], type, facts, seen, substitutions);
  if (local?.length && local.every((item) => item.type === "TSInterfaceDeclaration"))
    return mergeInterfaces(local, facts, seen, type, substitutions);
  return externalProps(type, name, facts, (part) =>
    classifiedProps(part, facts, seen, substitutions),
  );
}

function assertedObjectFacts(node, facts) {
  const type = assertedType(node);
  return type ? classifiedProps(type, facts) : null;
}

function memberExpressionStatus(member, facts, lookup) {
  const key = member.computed
    ? computedKey(member.property, facts.context)
    : keyName(member.property);
  const asserted = assertedObjectFacts(member.object, facts);
  if (asserted) {
    if (key != null && asserted.props?.has(key)) return "yes";
    if (key != null && asserted.unresolved?.has(key)) return "unresolved";
    return "no";
  }
  const object = unwrapSequence(member.object);
  if (object?.type !== "Identifier" || key == null) return "no";
  if (lookup(object, "objectTypes")?.has(key)) return "yes";
  if (lookup(object, "unresolvedMembers")?.has(key)) return "unresolved";
  return "no";
}

function objectInitFacts(node, facts, lookup) {
  const asserted = assertedObjectFacts(node, facts);
  if (asserted) return asserted;
  const init = unwrapSequence(node);
  if (init?.type !== "Identifier") return { props: null, unresolved: null };
  return { props: lookup(init, "objectTypes"), unresolved: lookup(init, "unresolvedMembers") };
}

function destructureMemberFacts(type, init, facts, lookup) {
  if (!type) return objectInitFacts(init, facts, lookup);
  const classified = classifiedProps(type, facts);
  if (classified.props || classified.unresolved) return classified;
  return reactTypeStatus(type, facts) === "unresolved"
    ? { props: null, unresolved: null, allUnresolved: true }
    : { props: null, unresolved: null };
}

module.exports = {
  assertedObjectFacts,
  classifiedProps,
  destructureMemberFacts,
  memberExpressionStatus,
  objectInitFacts,
};
